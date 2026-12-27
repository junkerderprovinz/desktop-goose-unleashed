//! The window somebody works in, which the goose shoves around or leaves alone. All places are in pixels.

use goose_core::kurbo::Rect;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
// A Mac shows full screen apps in a space of their own, where the goose never goes, and
// lets nobody move the windows of others without asking the user first.
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

pub use system::shift;
#[cfg(target_os = "linux")]
pub use system::{activate, pointer, shape, shared_settings, stand_apart, take};

/// The window in front, unless it belongs to one of our processes, is maximized or part of the desktop.
pub fn find(ours: &[u32]) -> Option<(u64, Rect)> {
    let id = system::front(ours)?;
    Some((id, system::rect(id).filter(|_| !system::maximized(id))?))
}

/// Notices when something fills the whole screen, such as a film or a game.
#[derive(Default)]
pub struct Cinema {
    last: Option<u64>,
}

impl Cinema {
    /// The film goes on while somebody types on another screen, so the last window on this one counts.
    pub fn is_open(&mut self, screen: Rect, ours: &[u32]) -> bool {
        let here = |id: &u64| system::rect(*id).is_some_and(|rect| screen.contains(rect.center()));
        self.last = system::front(ours).filter(here).or(self.last);
        self.last.is_some_and(|id| system::full_screen(id, screen))
    }
}

#[cfg(not(target_os = "macos"))]
fn covers(window: Rect, screen: Rect) -> bool {
    window.x0 <= screen.x0 && window.y0 <= screen.y0 && window.x1 >= screen.x1 && window.y1 >= screen.y1
}
