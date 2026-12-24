//! Lets the installer ask a running goose to quit. PommelPorter looks for two windows every
//! Wails program has, so this owns a pair with the same names.

use std::sync::OnceLock;
use std::{mem, ptr, thread};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, RegisterClassW, WM_CLOSE, WNDCLASSW, WNDPROC,
};

use super::ID;

type Leave = Box<dyn Fn() + Send + Sync>;

static LEAVE: OnceLock<Leave> = OnceLock::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn window(class: &str, title: &str, parent: HWND, answer: WNDPROC) {
    let (class, title) = (wide(class), wide(title));
    unsafe {
        RegisterClassW(&WNDCLASSW { lpszClassName: class.as_ptr(), lpfnWndProc: answer, ..mem::zeroed() });
        CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, parent, ptr::null_mut(), ptr::null_mut(), ptr::null());
    }
}

unsafe extern "system" fn quit(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message != WM_CLOSE {
        return unsafe { DefWindowProcW(window, message, w, l) };
    }
    if let Some(leave) = LEAVE.get() {
        leave();
    }
    0
}

pub fn listen(leave: impl Fn() + Send + Sync + 'static) {
    let _ = LEAVE.set(Box::new(leave));
    thread::spawn(|| {
        let lock = format!("wails-app-{ID}");
        // The installer looks for the lock first and takes the other window for granted.
        window("WailsWebviewWindow", "__wails_hidden_mainthread", ptr::null_mut(), Some(quit));
        window(&format!("{lock}-sic"), &format!("{lock}-siw"), HWND_MESSAGE, Some(DefWindowProcW));
        unsafe {
            let mut message = mem::zeroed();
            while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    });
}
