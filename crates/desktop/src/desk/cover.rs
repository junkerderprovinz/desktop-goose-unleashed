//! What the window over the whole screen needs beyond what winit knows.

use winit::window::Window;

#[cfg(windows)]
fn handle(window: &Window) -> windows_sys::Win32::Foundation::HWND {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get() as _,
        _ => std::ptr::null_mut(),
    }
}

/// Clicks go through to whatever lies below, or stay here. The window never takes the focus either way.
#[cfg(windows)]
pub fn let_through(window: &Window, on: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };

    let window = handle(window);
    let through = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) | WS_EX_NOACTIVATE as isize;
        SetWindowLongPtrW(window, GWL_EXSTYLE, if on { style | through } else { style & !through });
    }
}

#[cfg(not(windows))]
pub fn let_through(window: &Window, on: bool) {
    // Only a very old X server cannot do this, and there she takes every click.
    let _ = window.set_cursor_hittest(!on);
}

/// A see-through window on top still slows a game down, so on Windows it goes away altogether.
/// winit's own way to show it again would take the focus from whatever somebody is working in.
#[cfg(windows)]
pub fn step_aside(window: &Window, aside: bool) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow};

    unsafe { ShowWindow(handle(window), if aside { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
}

#[cfg(not(windows))]
pub fn step_aside(_: &Window, _: bool) {}
