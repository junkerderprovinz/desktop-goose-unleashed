use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use goose_core::kurbo::{Point, Rect, Size};
use goose_core::{Cursor, Goose};
use winit::dpi::{LogicalPosition, PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::monitor::MonitorHandle;
use winit::window::{CursorIcon, Window, WindowLevel};

use crate::desk::{cover, pointer};
use crate::files::Files;
use crate::paint::{Glass, Letters, Pixels, Sketch, Studio, Tiles};

/// Nothing has changed for so long that nobody will notice if the next change comes a moment later.
const STILL: Duration = Duration::from_millis(500);
const DOZE: Duration = Duration::from_millis(33);
/// Nobody looks at her at all.
const AWAY: Duration = Duration::from_millis(100);

/// The window over the whole screen that she walks on.
pub struct Stage {
    window: Arc<Window>,
    glass: Option<Glass>,
    /// The picture of the screen from a broken glass, until there is a new one. She stands in front of the screen by
    /// then, so it cannot be copied again.
    copy: Option<Rc<Pixels>>,
    letters: Letters,
    files: Files,
    /// In pixels.
    screen: Rect,
    scale: f64,
    beat: Duration,
    /// Nothing while nobody knows what is on the window.
    shown: Option<Sketch>,
    next: Sketch,
    changed: Instant,
    /// The boxes that take clicks, in pixels.
    taken: Vec<Rect>,
    /// Nothing while she has the pointer.
    cursor: Option<Cursor>,
    aside: bool,
    /// What the last frame is drawn on.
    drawn: Tiles,
    /// The parts of the screen that the window exists on.
    open: Tiles,
    /// The parts of it that were needed since it was last trimmed.
    needed: Tiles,
    trimmed: Instant,
}

impl Stage {
    pub fn open(events: &ActiveEventLoop, letters: Letters, files: Files) -> Result<Self, Box<dyn std::error::Error>> {
        let monitor = monitor(events).ok_or("there is no screen")?;
        let look = Window::default_attributes()
            .with_title("Desktop Goose Unleashed")
            .with_position(monitor.position())
            .with_inner_size(monitor.size())
            .with_decorations(false)
            .with_resizable(false)
            .with_transparent(true)
            .with_active(false)
            .with_visible(cfg!(not(target_os = "linux")))
            .with_window_level(WindowLevel::AlwaysOnTop);
        #[cfg(windows)]
        let look = {
            use winit::platform::windows::WindowAttributesExtWindows;
            look.with_skip_taskbar(true).with_no_redirection_bitmap(true)
        };
        let window = Arc::new(events.create_window(look)?);
        #[cfg(target_os = "linux")]
        {
            crate::desk::front::stand_apart(u64::from(window.id()) as u32);
            window.set_visible(true);
        }
        cover::take(&window, &[]);
        #[cfg(windows)]
        cover::spare_taskbar(&window);
        let glass = Glass::new(window.clone(), events.owned_display_handle(), letters.clone(), files.clone())?;
        let mut stage = Self {
            window,
            glass: Some(glass),
            copy: None,
            letters,
            files,
            screen: Rect::ZERO,
            scale: 1.,
            beat: DOZE,
            shown: None,
            next: Sketch::default(),
            changed: Instant::now(),
            taken: vec![],
            cursor: Some(Cursor::Arrow),
            aside: false,
            drawn: Tiles::default(),
            open: Tiles::default(),
            needed: Tiles::default(),
            trimmed: Instant::now(),
        };
        stage.measure(&monitor);
        stage.open.cover(stage.screen.size().to_rect(), stage.screen.size());
        Ok(stage)
    }

    fn measure(&mut self, monitor: &MonitorHandle) {
        let (at, size) = (monitor.position(), monitor.size());
        self.screen = Rect::from_origin_size((f64::from(at.x), f64::from(at.y)), (f64::from(size.width), f64::from(size.height)));
        self.scale = monitor.scale_factor();
        self.beat = beat(monitor.refresh_rate_millihertz().unwrap_or(60_000));
    }

    /// Follows the screen when it gets another size. Returns whether it did.
    pub fn fit(&mut self, events: &ActiveEventLoop) -> bool {
        let Some(monitor) = monitor(events) else { return false };
        let before = (self.screen, self.scale);
        self.measure(&monitor);
        if before == (self.screen, self.scale) {
            return false;
        }
        self.window.set_outer_position(PhysicalPosition::new(self.screen.x0, self.screen.y0));
        let _ = self.window.request_inner_size(PhysicalSize::new(self.screen.width(), self.screen.height()));
        self.stain();
        true
    }

    /// Builds what the graphics card has lost once more. Returns whether that was necessary and worked.
    pub fn mend(&mut self, events: &ActiveEventLoop) -> bool {
        if self.glass.as_ref().is_some_and(|glass| !glass.is_broken()) {
            return false;
        }
        // The window takes a new surface only when the old one is gone.
        if let Some(mut broken) = self.glass.take() {
            self.copy = broken.studio().take_screen();
        }
        self.glass = Glass::new(self.window.clone(), events.owned_display_handle(), self.letters.clone(), self.files.clone()).ok();
        if let Some(glass) = &mut self.glass
            && let Some(copy) = self.copy.take()
        {
            glass.studio().screen(copy);
        }
        self.stain();
        self.glass.is_some()
    }

    /// Whatever is on the window does not count any more.
    pub fn stain(&mut self) {
        self.shown = None;
        self.changed = Instant::now();
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn studio(&mut self) -> Option<&mut Studio> {
        self.glass.as_mut().map(Glass::studio)
    }

    pub fn screen(&self) -> Rect {
        self.screen
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn size(&self) -> Size {
        self.screen.size() / self.scale
    }

    /// Where the pointer is, seen from her.
    pub fn pointer(&self) -> Option<Point> {
        let at = pointer::place(self.scale)? - self.screen.origin().to_vec2();
        Some((at.to_vec2() / self.scale).to_point())
    }

    pub fn set_pointer(&self, at: Point) {
        // On Wayland the pointer belongs to the user alone.
        let _ = self.window.set_cursor_position(LogicalPosition::new(at.x, at.y));
    }

    /// Only these boxes take clicks.
    pub fn take(&mut self, mut boxes: Vec<Rect>) {
        // Only X11 knows windows with holes, elsewhere it depends on where the pointer is.
        if !cfg!(target_os = "linux") {
            let over = self.pointer().is_some_and(|at| boxes.iter().any(|area| area.contains(at)));
            boxes = if over { vec![self.size().to_rect()] } else { vec![] };
        }
        let boxes: Vec<Rect> = boxes.into_iter().map(|area| area.scale_from_origin(self.scale)).collect();
        if self.taken != boxes {
            cover::take(&self.window, &boxes);
            self.taken = boxes;
            self.widen();
        }
    }

    /// Lets the window exist where something is drawn or takes clicks. A window manager blends all of a window
    /// with every frame, and for a whole screen that keeps the graphics card busy.
    fn widen(&mut self) {
        if !cfg!(target_os = "linux") {
            return;
        }
        let mut needed = self.drawn.clone();
        self.taken.iter().for_each(|area| needed.cover(*area, self.screen.size()));
        self.needed.add(&needed);
        let before = self.open.clone();
        self.open.add(&needed);
        if self.open != before {
            cover::shape(&self.window, &self.open.boxes());
        }
    }

    /// Gives back what nothing was drawn on for a while. By then the last frame there is gone from the screen.
    fn trim(&mut self) {
        if !cfg!(target_os = "linux") || self.trimmed.elapsed() < STILL {
            return;
        }
        self.trimmed = Instant::now();
        let needed = std::mem::take(&mut self.needed);
        if self.open != needed {
            cover::shape(&self.window, &needed.boxes());
            self.open = needed;
        }
        self.widen();
    }

    pub fn show_cursor(&mut self, cursor: Option<Cursor>) {
        if self.cursor == cursor {
            return;
        }
        self.cursor = cursor;
        self.window.set_cursor_visible(cursor.is_some());
        if let Some(cursor) = cursor {
            self.window.set_cursor(match cursor {
                Cursor::Arrow => CursorIcon::Default,
                Cursor::Hand => CursorIcon::Pointer,
                Cursor::Grab => CursorIcon::Grab,
                Cursor::Grabbing => CursorIcon::Grabbing,
            });
        }
    }

    pub fn is_aside(&self) -> bool {
        self.aside
    }

    pub fn step_aside(&mut self, aside: bool) {
        self.aside = aside;
        cover::step_aside(&self.window, aside);
        self.stain();
    }

    pub fn draw(&mut self, goose: &Goose) {
        self.next.clear();
        if !self.aside {
            goose.draw(&mut self.next);
        }
        self.trim();
        if self.shown.as_ref() == Some(&self.next) {
            return;
        }
        if cfg!(target_os = "linux") {
            self.drawn = self.next.tiles(self.scale, self.screen.size());
            self.widen();
        }
        if self.glass.as_mut().is_some_and(|glass| glass.show(&self.next, self.scale)) {
            self.next = self.shown.replace(std::mem::take(&mut self.next)).unwrap_or_default();
            self.changed = Instant::now();
        }
    }

    /// How long she may rest until the next frame.
    pub fn pause(&self) -> Duration {
        if self.aside {
            AWAY
        } else if self.changed.elapsed() > STILL {
            DOZE.max(self.beat)
        } else {
            self.beat
        }
    }
}

fn monitor(events: &ActiveEventLoop) -> Option<MonitorHandle> {
    events.primary_monitor().or_else(|| events.available_monitors().next())
}

/// How long she shows one frame on a screen that refreshes this many times in a thousand seconds. More than
/// 50 to 100 frames a second would cost much power for little.
fn beat(refreshes: u32) -> Duration {
    let repeats = (refreshes / 50_000).max(1);
    Duration::from_secs_f64(1000. * f64::from(repeats) / f64::from(refreshes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_screen_shows_each_frame_several_times() {
        let rates = [30_000, 59_940, 75_000, 90_000, 120_000, 144_000, 165_000, 240_000, 360_000];
        let frames = rates.map(|rate| (1. / beat(rate).as_secs_f64()).round());
        assert_eq!(frames, [30., 60., 75., 90., 60., 72., 55., 60., 51.]);
    }
}
