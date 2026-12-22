use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, IsZoomed, SetWindowPos, GWL_STYLE, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    WS_CAPTION,
};

use crate::Rect;

// The desktop and the taskbar are windows too, and nobody wants those moved.
const SHELL: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub fn front() -> Option<i64> {
    let window = unsafe { GetForegroundWindow() };
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, &mut owner) };
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) } as usize;
    let class = String::from_utf16_lossy(&class[..length]);
    (!window.is_null() && owner != std::process::id() && !SHELL.contains(&class.as_str())).then_some(window as i64)
}

pub fn rect(id: i64) -> Option<Rect> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let found = unsafe { GetWindowRect(id as HWND, &mut r) } != 0;
    found.then(|| Rect {
        x: r.left.into(),
        y: r.top.into(),
        w: (r.right - r.left).into(),
        h: (r.bottom - r.top).into(),
    })
}

pub fn maximized(id: i64) -> bool {
    unsafe { IsZoomed(id as HWND) != 0 }
}

// With a taskbar that hides itself a maximized window covers the screen as well, but keeps its title bar.
pub fn full_screen(id: i64, screen: &Rect) -> bool {
    let window = id as HWND;
    let shown = unsafe { IsWindowVisible(window) != 0 && IsIconic(window) == 0 };
    let titled = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_CAPTION == WS_CAPTION;
    shown && !(titled && maximized(id)) && rect(id).is_some_and(|r| r.covers(screen))
}

pub fn shift(id: i64, x: i32) {
    let Some(r) = rect(id) else { return };
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(id as HWND, std::ptr::null_mut(), x, r.y as i32, 0, 0, flags) };
}
