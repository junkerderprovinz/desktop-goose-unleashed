//! The windows of this desktop, through the same engine as KnightSight's own panel.

use std::cell::RefCell;
use std::io;
use std::path::Path;

use knightsight_desk::win32::{Overlay, WindowsDesk, become_dpi_aware, open_windows};
use knightsight_desk::{Share, answer};
use knightsight_protocol::{Notes, Reply};
use serde_json::{Map, Value};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible, SetWindowLongPtrW, WS_EX_LAYERED,
    WS_EX_TRANSPARENT,
};

use crate::tools::{Computer, Window};

/// Every window but those of the goose herself. In her settings a brain could loosen its own leash.
pub struct Desktop {
    own: String,
    share: Option<Share<WindowsDesk>>,
}

impl Desktop {
    pub fn new() -> io::Result<Self> {
        // Otherwise the places of other programs come scaled.
        become_dpi_aware();
        let own = file_of(std::process::id()).ok_or_else(io::Error::last_os_error)?;
        Ok(Self { own: program(&own).into(), share: None })
    }

    fn open(&self) -> impl Iterator<Item = Window> {
        open_windows().into_iter().filter_map(|w| {
            let file = file_of(w.pid).unwrap_or_default();
            let name = Path::new(&file).file_name().unwrap_or_default().to_string_lossy().into_owned();
            let window = Window { id: w.handle as i64, title: w.title, program: name, width: w.bounds.width, height: w.bounds.height };
            (program(&file) != self.own).then_some(window)
        })
    }
}

impl Computer for Desktop {
    fn windows(&mut self) -> Option<Vec<Window>> {
        Some(self.open().collect())
    }

    fn pick(&mut self, id: i64) -> Result<(), String> {
        if !self.open().any(|w| w.id == id) {
            return Err(format!("There is no window {id}. Call windows for those that are open."));
        }
        let aside = Aside { own: self.own.clone(), moved: RefCell::default() };
        self.share = Some(Share::new(WindowsDesk::window(id as isize, aside)));
        Ok(())
    }

    fn ask(&mut self, request: &Value) -> Reply {
        let refused = |why: &str| Reply { error: Some(why.into()), ..Reply::default() };
        match &mut self.share {
            None => refused("Look at a window from windows first."),
            Some(share) if share.desk.is_gone() => refused("This window has closed. Call windows for those that are open."),
            share => answer(&request.to_string(), share.as_mut(), &mut |_: &Notes| Map::new()),
        }
    }
}

/// Keeps real clicks off the goose's own windows. One that landed on her speech bubble could answer
/// the question whether it is allowed.
struct Aside {
    own: String,
    /// Each with the style it had before.
    moved: RefCell<Vec<(isize, isize)>>,
}

const THROUGH: isize = (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize;

impl Overlay for Aside {
    fn step_aside(&self) {
        for window in top_windows() {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(window, &mut pid) };
            if file_of(pid).is_none_or(|file| program(&file) != self.own) {
                continue;
            }
            unsafe {
                let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
                SetWindowLongPtrW(window, GWL_EXSTYLE, style | THROUGH);
                self.moved.borrow_mut().push((window as isize, style));
            }
        }
    }

    fn step_back(&self) {
        for (window, style) in self.moved.take() {
            unsafe { SetWindowLongPtrW(window as HWND, GWL_EXSTYLE, style) };
        }
    }
}

fn top_windows() -> Vec<HWND> {
    unsafe extern "system" fn add(window: HWND, found: LPARAM) -> i32 {
        unsafe {
            if IsWindowVisible(window) != 0 {
                (*(found as *mut Vec<HWND>)).push(window);
            }
        }
        1
    }
    let mut found = Vec::new();
    unsafe { EnumWindows(Some(add), &raw mut found as LPARAM) };
    found
}

/// The program file of a process.
fn file_of(pid: u32) -> Option<String> {
    let mut path = [0; 1024];
    let mut length = path.len() as u32;
    let read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let read = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut length);
        CloseHandle(process);
        read
    };
    (read != 0).then(|| String::from_utf16_lossy(&path[..length as usize]))
}

/// The same for a goose who still runs from the file an update moved out of the way.
fn program(file: &str) -> &str {
    file.strip_suffix(".old").unwrap_or(file)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::thread;
    use std::time::Duration;
    use std::{env, fs, ptr};

    use serde_json::json;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DispatchMessageW, GetMessageW, MSG, SendMessageW, TranslateMessage, WM_GETTEXT, WS_EX_NOACTIVATE, WS_POPUP,
        WS_VISIBLE,
    };

    use super::*;

    const TITLE: &str = "A window of the goose's tests";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    // Started as a program of its own by the tests below.
    #[test]
    #[ignore = "opens a window until it is ended"]
    fn a_text_field() {
        let (class, title) = (wide("EDIT"), wide(TITLE));
        let (style, none) = (WS_POPUP | WS_VISIBLE, ptr::null_mut());
        unsafe {
            let own = GetModuleHandleW(ptr::null());
            let field =
                CreateWindowExW(WS_EX_NOACTIVATE, class.as_ptr(), title.as_ptr(), style, 40, 40, 320, 200, none, none, own, ptr::null());
            println!("\nwindow {}", field as isize);
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, none, 0, 0) > 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }

    struct Field {
        id: i64,
        program: Child,
    }

    impl Field {
        fn open(file: &Path) -> Self {
            let args = ["--exact", "desk::tests::a_text_field", "--ignored", "--nocapture"];
            let mut program = Command::new(file).args(args).stdout(Stdio::piped()).spawn().unwrap();
            let lines = BufReader::new(program.stdout.take().unwrap()).lines();
            let id = lines.map_while(Result::ok).find_map(|line| line.strip_prefix("window ")?.parse().ok()).unwrap();
            Self { id, program }
        }
    }

    impl Drop for Field {
        fn drop(&mut self) {
            let _ = self.program.kill();
            let _ = self.program.wait();
        }
    }

    #[test]
    #[ignore = "opens a window on the desktop"]
    fn a_window_of_another_program_is_looked_at_and_typed_into_until_it_closes() {
        let folder = env::temp_dir().join(format!("goose-sight-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let other = folder.join("other.exe");
        fs::copy(env::current_exe().unwrap(), &other).unwrap();

        let mut desk = Desktop::new().unwrap();
        assert!(desk.ask(&json!({ "cmd": "look" })).error.unwrap().contains("Look at a window"));
        let field = Field::open(&other);
        let listed = desk.windows().unwrap().into_iter().find(|w| w.id == field.id).unwrap();
        assert_eq!((listed.title.as_str(), listed.program.as_str()), (TITLE, "other.exe"));

        desk.pick(field.id).unwrap();
        let look = desk.ask(&json!({ "cmd": "look" }));
        assert_eq!((look.title.as_deref(), look.width), (Some(TITLE), Some(listed.width as u32)));
        assert!(look.image.unwrap().starts_with("iVBOR"));
        assert!(desk.ask(&json!({ "cmd": "type", "text": "Honk. " })).ok);
        thread::sleep(Duration::from_millis(200));
        let mut text = [0u16; 64];
        let length = unsafe { SendMessageW(field.id as HWND, WM_GETTEXT, text.len(), text.as_mut_ptr() as isize) };
        assert_eq!(String::from_utf16_lossy(&text[..length as usize]), format!("Honk. {TITLE}"));

        let id = field.id;
        drop(field);
        assert!(desk.ask(&json!({ "cmd": "key", "keys": "enter" })).error.unwrap().contains("closed"));
        assert!(desk.pick(id).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[ignore = "opens a window on the desktop"]
    fn a_window_of_the_goose_herself_is_neither_listed_nor_picked() {
        let field = Field::open(&env::current_exe().unwrap());
        let mut desk = Desktop::new().unwrap();
        assert!(desk.windows().unwrap().iter().all(|w| w.id != field.id));
        assert!(desk.pick(field.id).is_err());
    }

    #[test]
    #[ignore = "opens a window on the desktop"]
    fn a_real_click_goes_through_the_windows_of_the_goose() {
        let field = Field::open(&env::current_exe().unwrap());
        let style = || unsafe { GetWindowLongPtrW(field.id as HWND, GWL_EXSTYLE) };
        let before = style();
        let own = Desktop::new().unwrap().own;
        let aside = Aside { own, moved: RefCell::default() };
        aside.step_aside();
        assert_eq!(style() & THROUGH, THROUGH);
        aside.step_back();
        assert_eq!((style(), before & THROUGH), (before, 0));
    }

    #[test]
    fn the_file_that_ran_before_an_update_is_still_the_same_program() {
        assert_eq!(program(r"D:\Goose\goose.exe.old"), program(r"D:\Goose\goose.exe"));
        assert_ne!(program(r"D:\Goose\goose.exe"), program(r"D:\Other\goose.exe"));
    }
}
