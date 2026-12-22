//! The window somebody works in, which the goose shoves around or leaves alone.

use std::sync::atomic::{AtomicI64, Ordering};

use crate::Rect;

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

/// The window in front in physical pixels, unless it is ours, maximized or part of the desktop.
pub fn find() -> Option<(i64, Rect)> {
    let id = system::front()?;
    Some((id, system::rect(id).filter(|_| !system::maximized(id))?))
}

pub fn shift(id: i64, x: i32) {
    system::shift(id, x);
}

/// Whether something fills the whole screen, such as a film or a game. It keeps doing so
/// while somebody types on another screen.
pub fn fills(screen: &Rect) -> bool {
    static LAST: AtomicI64 = AtomicI64::new(0);
    if let Some(id) = system::front() {
        let here = system::rect(id).is_some_and(|r| screen.contains(r.x + r.w / 2.0, r.y + r.h / 2.0));
        if here {
            LAST.store(id, Ordering::Relaxed);
        }
    }
    let last = LAST.load(Ordering::Relaxed);
    last != 0 && system::full_screen(last, screen)
}
