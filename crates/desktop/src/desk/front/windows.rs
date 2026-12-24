use goose_core::kurbo::Rect;
use windows_sys::Win32::Foundation::{HWND, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
    IsZoomed, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WS_CAPTION,
};

use super::covers;

// The desktop and the taskbar are windows too, and nobody wants those moved.
const SHELL: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

pub fn front(ours: &[u32]) -> Option<u64> {
    let window = unsafe { GetForegroundWindow() };
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, &mut owner) };
    let mut class = [0u16; 64];
    let length = unsafe { GetClassNameW(window, class.as_mut_ptr(), class.len() as i32) } as usize;
    let class = String::from_utf16_lossy(&class[..length]);
    (!window.is_null() && !ours.contains(&owner) && !SHELL.contains(&class.as_str())).then_some(window as u64)
}

pub fn rect(id: u64) -> Option<Rect> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let found = unsafe { GetWindowRect(id as HWND, &mut r) } != 0;
    found.then(|| Rect::new(r.left.into(), r.top.into(), r.right.into(), r.bottom.into()))
}

pub fn maximized(id: u64) -> bool {
    unsafe { IsZoomed(id as HWND) != 0 }
}

// With a taskbar that hides itself a maximized window covers the screen as well, but keeps its title bar.
pub fn full_screen(id: u64, screen: Rect) -> bool {
    let window = id as HWND;
    let shown = unsafe { IsWindowVisible(window) != 0 && IsIconic(window) == 0 };
    let titled = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_CAPTION == WS_CAPTION;
    shown && !(titled && maximized(id)) && rect(id).is_some_and(|rect| covers(rect, screen))
}

pub fn shift(id: u64, x: i32) {
    let Some(rect) = rect(id) else { return };
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(id as HWND, std::ptr::null_mut(), x, rect.y0 as i32, 0, 0, flags) };
}
