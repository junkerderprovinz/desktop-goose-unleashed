//! Only the pixels around her go to the X server. A surface of the graphics card would copy the whole screen with
//! every frame, and on a computer with two cards the server would do that itself.

use std::fs::File;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use goose_core::kurbo::Rect;
use memmap2::MmapMut;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;
use x11rb::connection::Connection;
use x11rb::errors::ReplyError;
use x11rb::protocol::shm::{ConnectionExt as _, Seg};
use x11rb::protocol::xproto::{ChangeWindowAttributesAux, ConnectionExt as _, CreateGCAux, Gcontext, ImageFormat};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{Crop, Outcome, card};
use crate::files::Files;
use crate::paint::{Letters, Sketch, Studio, Tiles};

/// The see-through window over the whole screen.
pub struct Glass {
    canvas: Canvas,
    crop: Crop,
    lost: Arc<AtomicBool>,
    studio: Studio,
    /// What the last frame was drawn on.
    before: Tiles,
}

impl Glass {
    pub fn new(window: Arc<Window>, display: OwnedDisplayHandle, letters: Letters, files: Files) -> Outcome<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display)));
        let (_, device, queue) = pollster::block_on(card(&instance, None))?;
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device.set_device_lost_callback(move |_, _| flag.store(true, Ordering::Relaxed));

        // The order in which X keeps the colours of a pixel.
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let crop = Crop::new(device.clone(), queue.clone(), format);
        let studio = Studio::new(device, queue, format, letters, files);
        let canvas = Canvas::new(u64::from(window.id()) as u32)?;
        Ok(Self { canvas, crop, lost, studio, before: Tiles::default() })
    }

    pub fn studio(&mut self) -> &mut Studio {
        &mut self.studio
    }

    /// The driver was updated or gave up, and everything has to be built once more.
    pub fn is_broken(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Shows the sketch, which draws only on these tiles.
    pub fn show(&mut self, sketch: &Sketch, scale: f64, drawn: &Tiles) -> bool {
        let mut tiles = std::mem::replace(&mut self.before, drawn.clone());
        tiles.add(drawn);
        let boxes = tiles.boxes();
        if boxes.is_empty() {
            return true;
        }
        let canvas = &mut self.canvas;
        let put = self.crop.paint(&mut self.studio, sketch, scale, &boxes, |pixels| canvas.put(&boxes, pixels));
        if !matches!(put, Some(Ok(()))) {
            self.lost.store(true, Ordering::Relaxed);
            return false;
        }
        true
    }
}

/// A window that takes its pixels from memory.
struct Canvas {
    link: RustConnection,
    window: u32,
    depth: u8,
    pen: Gcontext,
    shared: Option<Shared>,
    /// Whether the server can look into our memory. One on another computer cannot.
    shares: bool,
}

struct Shared {
    segment: Seg,
    memory: MmapMut,
}

impl Canvas {
    fn new(window: u32) -> Outcome<Self> {
        let (link, _) = x11rb::connect(None)?;
        let depth = link.get_geometry(window)?.reply()?.depth;
        // The parts that appear stay clear until something is drawn there.
        link.change_window_attributes(window, &ChangeWindowAttributesAux::new().background_pixel(0))?.check()?;
        link.clear_area(false, window, 0, 0, 0, 0)?;
        let pen = link.generate_id()?;
        link.create_gc(pen, window, &CreateGCAux::new())?.check()?;
        Ok(Self { link, window, depth, pen, shared: None, shares: true })
    }

    /// Puts one box after the other onto the window.
    fn put(&mut self, boxes: &[Rect], pixels: &[u8]) -> Result<(), ReplyError> {
        // The server may still be reading the last frame.
        self.link.sync()?;
        self.share(pixels.len());
        if let Some(shared) = &mut self.shared {
            shared.memory[..pixels.len()].copy_from_slice(pixels);
        }
        let mut start = 0;
        for area in boxes {
            let (x, y, width, height) = (area.x0 as i16, area.y0 as i16, area.width() as u16, area.height() as u16);
            let end = start + usize::from(width) * usize::from(height) * 4;
            match &self.shared {
                Some(Shared { segment, .. }) => {
                    let (format, at) = (ImageFormat::Z_PIXMAP.into(), start as u32);
                    self.link.shm_put_image(
                        self.window,
                        self.pen,
                        width,
                        height,
                        0,
                        0,
                        width,
                        height,
                        x,
                        y,
                        self.depth,
                        format,
                        false,
                        *segment,
                        at,
                    )?;
                }
                None => {
                    let pixels = &pixels[start..end];
                    self.link.put_image(ImageFormat::Z_PIXMAP, self.window, self.pen, width, height, x, y, 0, self.depth, pixels)?;
                }
            }
            start = end;
        }
        Ok(self.link.flush()?)
    }

    /// Makes room for that many bytes in memory the server looks into.
    fn share(&mut self, size: usize) {
        let fits = |old: &Shared| (size..=4 * size).contains(&old.memory.len());
        if !self.shares || self.shared.as_ref().is_some_and(fits) {
            return;
        }
        if let Some(old) = self.shared.take() {
            let _ = self.link.shm_detach(old.segment);
        }
        self.shared = shared(&self.link, size);
        self.shares = self.shared.is_some();
    }
}

fn shared(link: &RustConnection, size: usize) -> Option<Shared> {
    link.shm_query_version().ok()?.reply().ok()?;
    let segment = link.generate_id().ok()?;
    let file = File::from(link.shm_create_segment(segment, size as u32, true).ok()?.reply().ok()?.shm_fd);
    // Nobody but the server knows this file, and it only reads.
    let memory = unsafe { MmapMut::map_mut(&file) }.ok()?;
    (memory.len() >= size).then_some(Shared { segment, memory })
}
