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
use crate::paint::{Glass, Letters, Sketch, Studio};

/// Nothing has changed for so long that nobody will notice if the next change comes a moment later.
const STILL: Duration = Duration::from_millis(500);
const DOZE: Duration = Duration::from_millis(33);
/// Nobody looks at her at all.
const AWAY: Duration = Duration::from_millis(100);

/// The window over the whole screen that she walks on.
pub struct Stage {
    window: Arc<Window>,
    glass: Option<Glass>,
    letters: Letters,
    files: Files,
    /// In pixels.
    screen: Rect,
    scale: f64,
    beat: Duration,
    shown: Sketch,
    next: Sketch,
    changed: Instant,
    /// The boxes that take clicks, in pixels.
    taken: Vec<Rect>,
    /// Nothing while she has the pointer.
    cursor: Option<Cursor>,
    aside: bool,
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
            letters,
            files,
            screen: Rect::ZERO,
            scale: 1.,
            beat: DOZE,
            shown: Sketch::default(),
            next: Sketch::default(),
            changed: Instant::now(),
            taken: vec![],
            cursor: Some(Cursor::Arrow),
            aside: false,
        };
        stage.measure(&monitor);
        Ok(stage)
    }

    fn measure(&mut self, monitor: &MonitorHandle) {
        let (at, size) = (monitor.position(), monitor.size());
        self.screen = Rect::from_origin_size((f64::from(at.x), f64::from(at.y)), (f64::from(size.width), f64::from(size.height)));
        self.scale = monitor.scale_factor();
        self.beat = Duration::from_secs_f64(1000. / f64::from(monitor.refresh_rate_millihertz().unwrap_or(60_000)));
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
        self.glass = None;
        self.glass = Glass::new(self.window.clone(), events.owned_display_handle(), self.letters.clone(), self.files.clone()).ok();
        self.stain();
        self.glass.is_some()
    }

    /// Whatever is on the window does not count any more.
    pub fn stain(&mut self) {
        self.shown.clear();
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
        }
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
        if self.next == self.shown {
            return;
        }
        if self.glass.as_mut().is_some_and(|glass| glass.show(&self.next, self.scale)) {
            std::mem::swap(&mut self.next, &mut self.shown);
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
