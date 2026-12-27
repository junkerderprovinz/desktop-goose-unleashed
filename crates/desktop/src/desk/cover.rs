//! What the window over the whole screen needs beyond what winit knows.

use goose_core::kurbo::Rect;
use winit::window::Window;

#[cfg(windows)]
fn handle(window: &Window) -> windows_sys::Win32::Foundation::HWND {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get() as _,
        _ => std::ptr::null_mut(),
    }
}

/// Only these boxes take clicks, everywhere else they go to whatever lies below. Outside Linux a window takes
/// all of them or none. It never takes the focus either way.
#[cfg(windows)]
pub fn take(window: &Window, boxes: &[Rect]) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
    };

    let window = handle(window);
    let through = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) | WS_EX_NOACTIVATE as isize;
        SetWindowLongPtrW(window, GWL_EXSTYLE, if boxes.is_empty() { style | through } else { style & !through });
    }
}

#[cfg(target_os = "macos")]
pub fn take(window: &Window, boxes: &[Rect]) {
    let _ = window.set_cursor_hittest(!boxes.is_empty());
}

#[cfg(target_os = "linux")]
pub fn take(window: &Window, boxes: &[Rect]) {
    super::front::take(u64::from(window.id()) as u32, boxes);
}

/// The window exists only on these boxes.
#[cfg(target_os = "linux")]
pub fn shape(window: &Window, boxes: &[Rect]) {
    super::front::shape(u64::from(window.id()) as u32, boxes);
}

#[cfg(not(target_os = "linux"))]
pub fn shape(_: &Window, _: &[Rect]) {}

/// Windows takes one of this size for a full-screen app and keeps a taskbar that hides itself below every other
/// window, unless this mark says otherwise. It reads the mark when a window appears.
#[cfg(windows)]
pub fn spare_taskbar(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::SetPropW;

    unsafe { SetPropW(handle(window), windows_sys::w!("NonRudeHWND"), 1 as _) };
    step_aside(window, true);
    step_aside(window, false);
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
