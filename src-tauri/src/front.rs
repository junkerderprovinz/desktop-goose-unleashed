use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsZoomed, SetWindowPos,
    SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

use crate::Rect;

// The desktop and the taskbar are windows too, and nobody wants those moved.
const SHELL: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

fn rect_of(window: HWND) -> Option<RECT> {
    let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    (unsafe { GetWindowRect(window, &mut rect) } != 0).then_some(rect)
}

/// The window in front in physical pixels, unless it is ours, maximized or part of the shell.
pub fn find() -> Option<(i64, Rect)> {
    let window = unsafe { GetForegroundWindow() };
    if window.is_null() || unsafe { IsZoomed(window) } != 0 {
        return None;
    }
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, &mut owner) };
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) } as usize;
    let class = String::from_utf16_lossy(&class[..length]);
    if owner == std::process::id() || SHELL.contains(&class.as_str()) {
        return None;
    }
    let r = rect_of(window)?;
    let rect = Rect {
        x: r.left.into(),
        y: r.top.into(),
        w: (r.right - r.left).into(),
        h: (r.bottom - r.top).into(),
    };
    Some((window as i64, rect))
}

pub fn shift(id: i64, x: i32) {
    let window = id as HWND;
    if let Some(rect) = rect_of(window) {
        let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
        unsafe { SetWindowPos(window, std::ptr::null_mut(), x, rect.top, 0, 0, flags) };
    }
}
