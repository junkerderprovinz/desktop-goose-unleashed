//! The other side of the program: started with `--window` it is one web window and takes its orders over stdin.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::sync::{Arc, Mutex};
use std::{mem, thread};

use serde_json::Value;
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{
    App, AppHandle, Context, Emitter, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    Wry,
};

#[cfg(target_os = "linux")]
use super::MARGIN;
use super::wire::{Ask, Kind, Order, Place};
use crate::store::web_folder;

// Windows of one program share a browser process only when they ask for the same arguments.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --autoplay-policy=no-user-gesture-required";

/// The calls of the page that wait for an answer. A call is known by its place in the list of all there were.
#[derive(Default)]
struct Desk {
    calls: u64,
    open: HashMap<u64, InvokeResolver<Wry>>,
}

impl Desk {
    fn ask(&mut self, name: &str, args: Value, resolver: Option<InvokeResolver<Wry>>) {
        self.calls += 1;
        if let Some(resolver) = resolver {
            self.open.insert(self.calls, resolver);
        }
        let ask = Ask { id: self.calls, name: name.into(), args };
        let mut out = stdout().lock();
        // When nobody listens any more the end of stdin closes the window.
        let _ = serde_json::to_writer(&mut out, &ask).map_err(Into::into).and_then(|()| out.write_all(b"\n")).and_then(|()| out.flush());
    }
}

pub fn run(kind: Kind, context: Context) {
    let mut orders = BufReader::new(stdin()).lines().map_while(Result::ok).filter_map(|line| serde_json::from_str(&line).ok());
    let Some(Order::Open { title, settings }) = orders.next() else { return };
    let desk = Arc::new(Mutex::new(Desk::default()));
    let (calls, events) = (desk.clone(), desk.clone());
    tauri::Builder::default()
        .invoke_handler(move |invoke| {
            let args = match invoke.message.payload() {
                InvokeBody::Json(args) => args.clone(),
                InvokeBody::Raw(_) => Value::Null,
            };
            let name = invoke.message.command().to_string();
            calls.lock().unwrap().ask(&name, args, Some(invoke.resolver));
            true
        })
        .on_window_event(move |window, event| {
            // A click beside a menu closes it.
            if kind == Kind::Menu && matches!(event, WindowEvent::Focused(false)) && window.is_visible().unwrap_or(false) {
                events.lock().unwrap().ask("left", Value::Null, None);
            }
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            let window = open(app, kind, &title, &settings)?;
            let handle = app.handle().clone();
            thread::spawn(move || {
                let mut spot = Spot::default();
                for order in orders {
                    obey(&handle, &window, &mut spot, &desk, order);
                }
                handle.exit(0);
            });
            Ok(())
        })
        .run(context)
        .expect("the web view starts");
}

fn open(app: &App, kind: Kind, title: &str, settings: &Value) -> tauri::Result<WebviewWindow> {
    let page = match kind {
        Kind::Settings => "settings/index.html".into(),
        Kind::Handover => "handover.html".into(),
        _ => format!("window.html#{}", kind.name()),
    };
    let page = WebviewUrl::App(page.into());
    let window = WebviewWindowBuilder::new(app, kind.name(), page).title(title).additional_browser_args(BROWSER_ARGS);
    let window = match web_folder() {
        Some(folder) if cfg!(windows) => window.data_directory(folder),
        _ => window,
    };
    let window = match kind {
        Kind::Handover => return window.visible(false).build(),
        Kind::Settings => window.inner_size(960., 760.).min_inner_size(420., 480.).center().theme(theme(&settings["theme"])),
        _ => {
            let window = window.visible(false).decorations(false).transparent(true).shadow(false).always_on_top(true).skip_taskbar(true);
            // Otherwise the page never hears of a picture that is dropped on it.
            let window = window.disable_drag_drop_handler();
            // GTK keeps a window that cannot be resized at the size it started with.
            window.resizable(cfg!(target_os = "linux")).accept_first_mouse(true)
        }
    };
    // GTK knows only whole scales and WebKit takes the rest from the size of the letters, which is not always the scale
    // she is drawn at. The page gets that one with its place.
    #[cfg(target_os = "linux")]
    if kind != Kind::Settings
        && let Some(settings) = gtk::Settings::default()
    {
        gtk::prelude::GtkSettingsExt::set_gtk_xft_dpi(&settings, 96 * 1024);
    }
    let link = include_str!("link.js").replace("SETTINGS", &settings.to_string());
    let window = window.initialization_script(link).build()?;
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::{GtkWindowExt, WidgetExtManual};

        // The window manager does not know the window any sooner.
        window.gtk_window()?.connect_map_event(|window, _| {
            if window.gets_focus_on_map() {
                activate(window);
            }
            gtk::glib::Propagation::Proceed
        });
    }
    Ok(window)
}

/// Where the window belongs, and whether it is up there.
#[derive(Default)]
struct Spot {
    /// The place GTK has not come round to. A newer one takes it over, so a window that is pulled larger never runs
    /// after places that are out of date.
    #[cfg(target_os = "linux")]
    next: Arc<Mutex<Option<Place>>>,
    up: bool,
}

#[cfg(target_os = "linux")]
fn put(window: &WebviewWindow, spot: &Spot, place: Place) -> tauri::Result<()> {
    if spot.next.lock().unwrap().replace(place).is_some() {
        return Ok(());
    }
    let (own, next) = (window.clone(), spot.next.clone());
    window.run_on_main_thread(move || {
        let place = next.lock().unwrap().take();
        if let Some(Err(e)) = place.map(|place| move_to(&own, place)) {
            eprintln!("{e}");
        }
    })
}

/// Size and position go to the X server in one request. Sent one after the other they overtake each other, and the
/// side that should stay where it is jumps.
#[cfg(target_os = "linux")]
fn move_to(window: &WebviewWindow, place: Place) -> tauri::Result<()> {
    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::{GtkWindowExt, WidgetExt};

    let scale = window.scale_factor()?;
    window.set_zoom(place.scale / scale)?;
    let at = PhysicalPosition::new(place.x, place.y).to_logical::<i32>(scale);
    let size = PhysicalSize::new(place.width, place.height).to_logical::<i32>(scale);
    let own = window.gtk_window()?;
    own.resize(size.width, size.height);
    match own.window().filter(|_| own.is_visible()) {
        Some(shown) => shown.move_resize(at.x, at.y, size.width, size.height),
        None => own.move_(at.x, at.y),
    }
    // The margin takes no clicks. On X11 a window can say so once and for all, without a word about the pointer,
    // which is hard to come by under Wayland.
    let margin = MARGIN * place.scale / scale;
    let inner = |side: i32| (f64::from(side) - 2. * margin) as i32;
    let page = RectangleInt::new(margin as i32, margin as i32, inner(size.width), inner(size.height));
    own.input_shape_combine_region(Some(&Region::create_rectangle(&page)));
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn put(window: &WebviewWindow, _: &Spot, place: Place) -> tauri::Result<()> {
    let size = PhysicalSize::new(place.width, place.height);
    window.set_size(size)?;
    window.set_position(PhysicalPosition::new(place.x, place.y))?;
    // On the way to a screen with another scale Windows changes the size.
    window.set_size(size)
}

/// KWin lets no program take the focus from the window somebody works in, except for a pager.
#[cfg(target_os = "linux")]
fn activate(window: &gtk::ApplicationWindow) {
    use gtk::prelude::{Cast, WidgetExt};

    if let Some(window) = window.window().and_then(|window| window.downcast::<gdkx11::X11Window>().ok()) {
        crate::desk::front::activate(window.xid() as u32);
    }
}

fn focus(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        let own = window.clone();
        window.run_on_main_thread(move || {
            if let Ok(window) = own.gtk_window() {
                activate(&window);
            }
        })?;
    }
    window.set_focus()
}

fn come_up(window: &WebviewWindow, focus: bool) -> tauri::Result<()> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::GtkWindowExt;

        let own = window.clone();
        window.run_on_main_thread(move || {
            if let Ok(window) = own.gtk_window() {
                window.set_focus_on_map(focus);
            }
        })?;
    }
    // A window that cannot take the focus does not get it from Windows when it comes up.
    #[cfg(windows)]
    window.set_focusable(focus)?;
    window.show()?;
    if focus {
        return window.set_focus();
    }
    #[cfg(windows)]
    window.set_focusable(true)?;
    Ok(())
}

/// Nothing for `system`, which the window follows by itself.
fn theme(wanted: &Value) -> Option<Theme> {
    match wanted.as_str() {
        Some("dark") => Some(Theme::Dark),
        Some("light") => Some(Theme::Light),
        _ => None,
    }
}

fn obey(app: &AppHandle, window: &WebviewWindow, spot: &mut Spot, desk: &Mutex<Desk>, order: Order) {
    let done = match order {
        Order::Open { .. } => Ok(()),
        Order::Place { at: place, focus } => {
            let moved = put(window, spot, place);
            if mem::replace(&mut spot.up, true) { moved } else { moved.and_then(|()| come_up(window, focus)) }
        }
        Order::LetThrough(on) => window.set_ignore_cursor_events(on),
        Order::Hide => {
            *spot = Spot::default();
            window.hide()
        }
        // A window that is just closing has no answer to the last question.
        Order::Front => window
            .unminimize()
            .and_then(|()| focus(window))
            .and_then(|()| window.is_visible())
            .map(|_| desk.lock().unwrap().ask("came", Value::Null, None)),
        Order::Title(title) => window.set_title(&title),
        Order::Theme(wanted) => window.set_theme(theme(&wanted)),
        Order::Event { name, payload } => app.emit(&name, payload),
        Order::Reply { id, answer } => {
            let resolver = desk.lock().unwrap().open.remove(&id);
            match (resolver, answer) {
                (Some(resolver), Ok(value)) => resolver.resolve(value),
                (Some(resolver), Err(why)) => resolver.reject(why),
                (None, _) => {}
            }
            Ok(())
        }
    };
    if let Err(e) = done {
        eprintln!("{e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_bar_follows_the_design_and_otherwise_the_system() {
        let picked = ["dark", "light", "system"].map(|name| theme(&name.into()));
        assert_eq!(picked, [Some(Theme::Dark), Some(Theme::Light), None]);
        assert_eq!(theme(&Value::Null), None);
    }
}
