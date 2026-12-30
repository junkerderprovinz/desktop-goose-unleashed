use goose_core::kurbo::Rect;
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GWL_STYLE, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, IsZoomed, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WS_CAPTION,
    WS_EX_TOOLWINDOW,
};
use windows_sys::core::BOOL;

use super::{comes_from_a_game_store, covers};

// The desktop and the taskbar are windows too, and nobody wants those moved.
const SHELL: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

fn owner(window: HWND) -> u32 {
    let mut owner = 0;
    unsafe { GetWindowThreadProcessId(window, &mut owner) };
    owner
}

pub fn front(ours: &[u32]) -> Option<u64> {
    let window = unsafe { GetForegroundWindow() };
    let owner = owner(window);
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

/// A window on another virtual desktop counts as visible and is only cloaked.
fn is_shown(window: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), 4);
        IsWindowVisible(window) != 0 && IsIconic(window) == 0 && cloaked == 0
    }
}

/// Every window somebody can see, apart from small helpers without a button in the taskbar.
pub fn shown() -> Vec<u64> {
    unsafe extern "system" fn note(window: HWND, found: LPARAM) -> BOOL {
        unsafe {
            let helper = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
            if is_shown(window) && !helper {
                (*(found as *mut Vec<u64>)).push(window as u64);
            }
        }
        1
    }

    let mut found = Vec::new();
    unsafe { EnumWindows(Some(note), (&raw mut found) as LPARAM) };
    found
}

pub fn is_game(id: u64) -> bool {
    program(owner(id as HWND)).is_some_and(|path| comes_from_a_game_store(&path))
}

fn program(owner: u32) -> Option<String> {
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, owner);
        if process.is_null() {
            return None;
        }
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, path.as_mut_ptr(), &mut length) != 0;
        CloseHandle(process);
        found.then(|| String::from_utf16_lossy(&path[..length as usize]))
    }
}

pub fn full_screen(id: u64, screen: Rect) -> bool {
    let window = id as HWND;
    let titled = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_CAPTION == WS_CAPTION;
    is_shown(window) && rect(id).is_some_and(|rect| fills(rect, titled, maximized(id), screen))
}

// With a taskbar that hides itself an ordinary window can cover the screen as well, but its frame lies past the edges.
fn fills(window: Rect, titled: bool, maximized: bool, screen: Rect) -> bool {
    if titled { window == screen && !maximized } else { covers(window, screen) }
}

pub fn shift(id: u64, x: i32) {
    let Some(rect) = rect(id) else { return };
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS;
    unsafe { SetWindowPos(id as HWND, std::ptr::null_mut(), x, rect.y0 as i32, 0, 0, flags) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0., 0., 3240., 2160.);

    #[test]
    fn a_process_tells_which_program_it_runs() {
        let ours = std::env::current_exe().unwrap();
        // A drive of the network shows up under its own address.
        assert!(program(std::process::id()).unwrap().ends_with(ours.file_name().unwrap().to_str().unwrap()));
        assert_eq!(program(0), None);
    }

    #[test]
    fn a_window_without_a_title_bar_fills_the_screen() {
        assert!(fills(SCREEN, false, false, SCREEN));
        assert!(fills(SCREEN, false, true, SCREEN));
        assert!(!fills(Rect::new(0., 0., 3240., 2100.), false, false, SCREEN));
    }

    #[test]
    fn a_window_with_its_frame_past_the_edges_is_an_ordinary_one() {
        let window = Rect::new(-12., 0., 3252., 2172.);
        assert!(!fills(window, true, true, SCREEN));
        assert!(!fills(window, true, false, SCREEN));
    }

    #[test]
    fn a_store_app_keeps_its_title_bar_in_full_screen() {
        assert!(fills(SCREEN, true, false, SCREEN));
    }
}
