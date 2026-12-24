#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Wry};

use host::Programs;

mod autostart;
mod front;
mod host;
#[cfg(windows)]
mod installer;
mod screen;
mod system;
mod update;

// Windows of one app share a browser process only when they ask for the same arguments,
// so this repeats the line of the main window in tauri.conf.json.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --autoplay-policy=no-user-gesture-required";

/// The name on the session bus, for the start with the computer and for the installer.
const ID: &str = "io.github.junkerderprovinz.desktop_goose_unleashed";

#[derive(Deserialize, Serialize, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }

    fn covers(&self, other: &Rect) -> bool {
        self.contains(other.x, other.y) && self.contains(other.x + other.w, other.y + other.h)
    }
}

#[derive(Default)]
struct Hits(Mutex<Vec<Rect>>);

#[tauri::command]
fn set_hit_rects(rects: Vec<Rect>, hits: State<Hits>) {
    *hits.0.lock().unwrap() = rects;
}

/// Keeps what a window stores where the uninstaller clears it when asked to.
fn with_memory<'a, M: Manager<Wry>>(app: &M, window: WebviewWindowBuilder<'a, Wry, M>) -> tauri::Result<WebviewWindowBuilder<'a, Wry, M>> {
    if !cfg!(windows) {
        return Ok(window);
    }
    Ok(window.data_directory(app.path().data_dir()?.join("desktop-goose-unleashed.exe")))
}

// Async, because creating a window inside a synchronous command blocks the event loop on Windows.
#[tauri::command]
async fn open_settings(app: AppHandle, title: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("settings") {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let window = WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings/index.html".into()))
        .title(title)
        .inner_size(960.0, 760.0)
        .min_inner_size(420.0, 480.0)
        .center()
        .additional_browser_args(BROWSER_ARGS);
    with_memory(&app, window)
        .and_then(WebviewWindowBuilder::build)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct Front {
    id: i64,
    #[serde(flatten)]
    rect: Rect,
}

#[tauri::command]
fn front_window(window: WebviewWindow) -> Option<Front> {
    front::find().map(|(id, rect)| {
        let scale = window.scale_factor().unwrap_or(1.0);
        let rect = Rect { x: rect.x / scale, y: rect.y / scale, w: rect.w / scale, h: rect.h / scale };
        Front { id, rect }
    })
}

#[tauri::command]
fn move_window(id: i64, x: i32) {
    front::shift(id, x);
}

#[tauri::command(async)]
fn full_screen(window: WebviewWindow) -> Option<bool> {
    let (at, size) = (window.outer_position().ok()?, window.outer_size().ok()?);
    Some(front::fills(&Rect { x: at.x.into(), y: at.y.into(), w: size.width.into(), h: size.height.into() }))
}

// A see-through window on top still slows a game down, so on Windows it goes away altogether.
// Tauri's own show would take the focus from whatever somebody is working in.
#[tauri::command]
fn step_aside(window: WebviewWindow, aside: bool) {
    #[cfg(windows)]
    if let Ok(handle) = window.hwnd() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};
        unsafe { ShowWindow(handle.0, if aside { SW_HIDE } else { SW_SHOWNOACTIVATE }) };
    }
    #[cfg(not(windows))]
    let _ = (window, aside);
}

#[tauri::command(async)]
fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err(format!("{url} is not a web page"));
    }
    let mut why = String::new();
    for mut opener in open::commands(url) {
        #[cfg(target_os = "linux")]
        host::leave_appimage(&mut opener);
        match opener.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => why = e.to_string(),
        }
    }
    Err(why)
}

#[tauri::command]
fn quit(app: AppHandle, programs: State<Programs>) {
    host::stop_all(&programs);
    app.exit(0);
}

// The window covers the whole screen and lets every click through, except where the page
// says something of its own is drawn there, such as the goose or its panel.
fn watch_cursor(app: AppHandle) {
    let window = app.get_webview_window("main").unwrap();
    thread::spawn(move || {
        let mut ignoring = true;
        loop {
            thread::sleep(Duration::from_millis(16));
            let (Ok(cursor), Ok(origin)) = (window.cursor_position(), window.outer_position()) else {
                continue;
            };
            let scale = window.scale_factor().unwrap_or(1.0);
            let x = (cursor.x - origin.x as f64) / scale;
            let y = (cursor.y - origin.y as f64) / scale;
            let over = app.state::<Hits>().0.lock().unwrap().iter().any(|r| r.contains(x, y));
            if over == ignoring {
                ignoring = !over;
                let _ = window.set_ignore_cursor_events(ignoring);
            }
        }
    });
}

/// The installer and the update task start the program with arguments for a job without a window.
fn job(version: &str) -> Option<Result<(), String>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    Some(match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--autostart", on] => autostart::autostart_set(on == "on"),
        #[cfg(windows)]
        ["--update"] => update::installed::update(version, false),
        #[cfg(windows)]
        ["--update", "now"] => update::installed::update(version, true),
        _ => return None,
    })
}

fn main() {
    let context = tauri::generate_context!();
    if let Some(done) = job(&context.package_info().version.to_string()) {
        std::process::exit(done.is_err().into());
    }
    #[cfg(unix)]
    host::adopt_path();
    // On Wayland an app may neither place its windows nor ask where the pointer is.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        std::env::set_var("GDK_BACKEND", "x11,*");
    }
    // Whoever starts her a second time is looking for her, so the settings open instead.
    let single = tauri_plugin_single_instance::Builder::new()
        .callback(|app, _, _| drop(app.emit("again", ())))
        .dbus_id(ID)
        .build();
    tauri::Builder::default()
        .plugin(single)
        .manage(Hits::default())
        .manage(Programs::default())
        .manage(update::Updates::default())
        .invoke_handler(tauri::generate_handler![
            set_hit_rects,
            open_settings,
            front_window,
            move_window,
            full_screen,
            step_aside,
            screen::screenshot,
            autostart::autostart_get,
            autostart::autostart_set,
            open_url,
            update::update_stand,
            update::update_check,
            update::update_install,
            update::update_restart,
            update::update_auto,
            quit,
            host::prepare,
            host::program_start,
            host::program_send,
            host::program_close,
            host::program_stop,
            host::request,
            host::read_text,
            host::write_text,
            host::list_folder,
            host::real_path,
            host::secret_get,
            host::secret_set,
        ])
        .setup(|app| {
            // First, because on a busy computer the web view below takes half a minute to open.
            #[cfg(windows)]
            installer::listen(app.handle().clone());
            let window = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?;
            let window = with_memory(app, window)?.build()?;
            if let Some(monitor) = window.primary_monitor()? {
                window.set_position(*monitor.position())?;
                window.set_size(*monitor.size())?;
            }
            // On Linux only a window that has been shown can let clicks through.
            window.show()?;
            window.set_ignore_cursor_events(true)?;
            watch_cursor(app.handle().clone());
            update::watch(app.handle().clone());
            Ok(())
        })
        .run(context)
        .expect("failed to start");
}
