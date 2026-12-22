//! Lets the installer ask a running goose to quit. PommelPorter looks for two windows every
//! Wails program has, so this owns a pair with the same names.

use std::sync::OnceLock;
use std::{mem, ptr, thread};

use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, HWND_MESSAGE, WM_CLOSE, WNDCLASSW,
};

static APP: OnceLock<AppHandle> = OnceLock::new();

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe fn window(class: &str, title: &str, parent: HWND, answer: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) {
    let (class, title) = (wide(class), wide(title));
    RegisterClassW(&WNDCLASSW { lpszClassName: class.as_ptr(), lpfnWndProc: Some(answer), ..mem::zeroed() });
    CreateWindowExW(0, class.as_ptr(), title.as_ptr(), 0, 0, 0, 0, 0, parent, ptr::null_mut(), ptr::null_mut(), ptr::null());
}

unsafe extern "system" fn quit(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message != WM_CLOSE {
        return DefWindowProcW(window, message, w, l);
    }
    if let Some(app) = APP.get() {
        crate::host::stop_all(&app.state());
        app.exit(0);
    }
    0
}

pub fn listen(app: AppHandle) {
    let _ = APP.set(app);
    thread::spawn(|| unsafe {
        let lock = format!("wails-app-{}", crate::ID);
        // The installer looks for the lock first and takes the other window for granted.
        window("WailsWebviewWindow", "__wails_hidden_mainthread", ptr::null_mut(), quit);
        window(&format!("{lock}-sic"), &format!("{lock}-siw"), HWND_MESSAGE, DefWindowProcW);
        let mut message = mem::zeroed();
        while GetMessageW(&mut message, ptr::null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    });
}
