//! The other side of the program: started with `--window` it is one web window and takes its orders over stdin.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write, stdin, stdout};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::Value;
use tauri::ipc::{InvokeBody, InvokeResolver};
use tauri::{
    App, AppHandle, Context, Emitter, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, Wry,
};

use super::wire::{Ask, Kind, Order};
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
                for order in orders {
                    obey(&handle, &window, &desk, order);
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
        Kind::Settings => window.inner_size(960., 760.).min_inner_size(420., 480.).center(),
        _ => {
            window.visible(false).decorations(false).transparent(true).shadow(false).resizable(false).always_on_top(true).skip_taskbar(true)
        }
    };
    let link = include_str!("link.js").replace("SETTINGS", &settings.to_string());
    window.initialization_script(link).build()
}

fn obey(app: &AppHandle, window: &WebviewWindow, desk: &Mutex<Desk>, order: Order) {
    let done = match order {
        Order::Open { .. } => Ok(()),
        Order::Place(place) => {
            let moved = window
                .set_size(PhysicalSize::new(place.width, place.height))
                .and_then(|()| window.set_position(PhysicalPosition::new(place.x, place.y)));
            if window.is_visible().unwrap_or(false) { moved } else { moved.and_then(|()| window.show()).and_then(|()| window.set_focus()) }
        }
        Order::Hide => window.hide(),
        Order::Front => window.unminimize().and_then(|()| window.set_focus()),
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
