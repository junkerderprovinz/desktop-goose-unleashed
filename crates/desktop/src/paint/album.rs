use std::collections::HashMap;
use std::io::Cursor;
use std::rc::Rc;

use goose_core::kurbo::Size;
use goose_core::{Picture, Tint};
use vello_hybrid::{TextureBindings, TextureId};

use super::tint;
use crate::files::Files;

/// A picture nobody has drawn for this many frames makes room again.
const FORGOTTEN: u64 = 3600;
/// How far a picture may be blown up before the next larger size takes over.
const STRETCH: f64 = 1.1;

/// A picture in memory, without its alpha multiplied in.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub colors: Vec<[u8; 4]>,
}

impl Pixels {
    pub fn read(file: &[u8]) -> Option<Self> {
        let picture = image::load_from_memory(file).ok()?.into_rgba8();
        let (width, height) = picture.dimensions();
        Some(Self { width, height, colors: picture.into_raw().as_chunks().0.to_vec() })
    }

    pub fn size(file: &[u8]) -> Option<Size> {
        let (width, height) = image::ImageReader::new(Cursor::new(file)).with_guessed_format().ok()?.into_dimensions().ok()?;
        Some(Size::new(width.into(), height.into()))
    }

    fn half(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let at = |x: u32, y: u32| self.colors[(y.min(self.height - 1) * self.width + x.min(self.width - 1)) as usize];
        let mut colors = Vec::with_capacity((width * height) as usize);
        for y in 0..height {
            for x in 0..width {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| at(2 * x + dx, 2 * y + dy).map(u32::from));
                let alpha: u32 = four.iter().map(|c| c[3]).sum();
                // See-through pixels have a colour as well, which must not bleed into the edge.
                let mix = |i: usize| (four.iter().map(|c| c[i] * c[3]).sum::<u32>() + alpha / 2).checked_div(alpha).unwrap_or(0) as u8;
                colors.push([mix(0), mix(1), mix(2), ((alpha + 2) / 4) as u8]);
            }
        }
        Self { width, height, colors }
    }

    fn tinted(&self, tint: Tint) -> Vec<[u8; 4]> {
        let mut colors = self.colors.clone();
        tint::apply(tint, &mut colors);
        for color in &mut colors {
            let alpha = u16::from(color[3]);
            for c in &mut color[..3] {
                *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
            }
        }
        colors
    }
}

/// A picture on the graphics card.
#[derive(Clone, Copy)]
pub struct Print {
    pub id: TextureId,
    pub width: u32,
    pub height: u32,
}

struct Kept<T> {
    it: T,
    seen: u64,
}

/// Every picture she needs, read when it is first drawn and tinted once.
pub struct Album {
    device: wgpu::Device,
    queue: wgpu::Queue,
    files: Files,
    own: Vec<Vec<u8>>,
    /// Halved as often as the number says.
    pixels: HashMap<(Picture, u32), Kept<Option<Rc<Pixels>>>>,
    prints: HashMap<(Picture, u32, Tint), Kept<Print>>,
    bindings: TextureBindings,
    frame: u64,
    next: u64,
}

impl Album {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, files: Files) -> Self {
        Self {
            device,
            queue,
            files,
            own: vec![],
            pixels: HashMap::new(),
            prints: HashMap::new(),
            bindings: TextureBindings::new(),
            frame: 0,
            next: 0,
        }
    }

    pub fn bindings(&self) -> &TextureBindings {
        &self.bindings
    }

    /// The memes the user brought along, as picture files.
    pub fn own(&mut self, files: Vec<Vec<u8>>) {
        self.drop_if(|picture| matches!(picture, Picture::Own(_)));
        self.own = files;
    }

    pub fn screen(&mut self, pixels: impl Into<Rc<Pixels>>) {
        self.drop_if(|picture| *picture == Picture::Screen);
        let kept = Kept { it: Some(pixels.into()), seen: self.frame };
        self.pixels.insert((Picture::Screen, 0), kept);
    }

    /// The picture of the screen, for the album that takes the place of this one.
    pub fn take_screen(&mut self) -> Option<Rc<Pixels>> {
        self.pixels.remove(&(Picture::Screen, 0))?.it
    }

    fn drop_if(&mut self, gone: impl Fn(&Picture) -> bool) {
        self.pixels.retain(|(picture, _), _| !gone(picture));
        self.prints.retain(|(picture, ..), print| {
            let gone = gone(picture);
            if gone {
                self.bindings.remove(print.it.id);
            }
            !gone
        });
    }

    /// Lets go of what has not been drawn for a while.
    pub fn turn_page(&mut self) {
        self.frame += 1;
        let old = self.frame.saturating_sub(FORGOTTEN);
        self.pixels.retain(|_, kept| kept.seen >= old);
        self.prints.retain(|_, kept| {
            if kept.seen < old {
                self.bindings.remove(kept.it.id);
            }
            kept.seen >= old
        });
    }

    /// The picture for a place where all of it would take `size` pixels of the screen.
    pub fn print(&mut self, picture: &Picture, tint: Tint, size: Size) -> Option<Print> {
        let full = self.pixels(picture, 0)?;
        let spare = (f64::from(full.width) / size.width).min(f64::from(full.height) / size.height) * STRETCH;
        let halvings = spare.log2().floor().clamp(0., 4.) as u32;
        let key = (picture.clone(), halvings, tint);
        if let Some(kept) = self.prints.get_mut(&key) {
            kept.seen = self.frame;
            return Some(kept.it);
        }
        let pixels = self.pixels(picture, halvings)?;
        let print = self.upload(&pixels, tint);
        self.prints.insert(key, Kept { it: print, seen: self.frame });
        Some(print)
    }

    fn pixels(&mut self, picture: &Picture, halvings: u32) -> Option<Rc<Pixels>> {
        let key = (picture.clone(), halvings);
        if let Some(kept) = self.pixels.get_mut(&key) {
            kept.seen = self.frame;
            return kept.it.clone();
        }
        let pixels = if halvings > 0 {
            Some(self.pixels(picture, halvings - 1)?.half())
        } else {
            match picture {
                Picture::Ours(name) => (self.files)(&format!("{name}.webp")).and_then(|file| Pixels::read(&file)),
                Picture::Own(i) => self.own.get(*i).and_then(|file| Pixels::read(file)),
                Picture::Screen => None,
            }
        };
        let pixels = pixels.map(Rc::new);
        self.pixels.insert(key, Kept { it: pixels.clone(), seen: self.frame });
        pixels
    }

    fn upload(&mut self, pixels: &Pixels, tint: Tint) -> Print {
        let (width, height) = (pixels.width, pixels.height);
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None };
        self.queue.write_texture(texture.as_image_copy(), pixels.tinted(tint).as_flattened(), layout, size);
        self.next += 1;
        let id = TextureId(self.next);
        self.bindings.insert(id, texture.create_view(&Default::default()));
        Print { id, width, height }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_picture_keeps_its_edge_clean() {
        let (red, clear) = ([200, 0, 0, 255], [0, 255, 0, 0]);
        let half = Pixels { width: 2, height: 2, colors: vec![red, clear, red, clear] }.half();
        assert_eq!(half.colors, [[200, 0, 0, 128]]);
    }
}
