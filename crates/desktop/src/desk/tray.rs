//! Her icon beside the clock, with everything she can be asked for.

use goose_core::MenuAct;
use serde_json::{from_value, json};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{Outcome, text};
use crate::words::Words;

const NAME: &str = "Desktop Goose Unleashed";
const PICTURE: &[u8] =
    if cfg!(target_os = "macos") { include_bytes!("../../icons/128x128.png") } else { include_bytes!("../../icons/32x32.png") };

#[derive(Clone, Debug, PartialEq)]
enum Entry {
    Act(MenuAct, String),
    Line,
    Group(String, Vec<Entry>),
}

pub struct Tray {
    seat: Seat,
    offer: Option<(Vec<MenuAct>, bool, &'static str)>,
}

impl Tray {
    /// Has to be called where the event loop runs.
    pub fn open(pick: impl Fn(MenuAct) + Clone + Send + Sync + 'static) -> Outcome<Self> {
        let picked = pick.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
            if let Ok(act) = from_value(json!(event.id.0)) {
                picked(act);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event
                && !cfg!(target_os = "macos")
            {
                pick(MenuAct::Ask);
            }
        }));
        Ok(Self { seat: Seat::take()?, offer: None })
    }

    pub fn offer(&mut self, acts: Vec<MenuAct>, sound: bool, words: &Words) {
        let offer = Some((acts, sound, words.language));
        if self.offer != offer {
            self.offer = offer;
            let (acts, ..) = self.offer.as_ref().unwrap();
            self.seat.show(entries(acts, sound, words));
        }
    }
}

fn entries(acts: &[MenuAct], sound: bool, words: &Words) -> Vec<Entry> {
    let (mut top, mut toys, mut rest) = (vec![], vec![], vec![]);
    for act in acts {
        let (place, name) = match act {
            MenuAct::Ask => (&mut top, "newTask"),
            MenuAct::Meme => (&mut top, "bringMeme"),
            MenuAct::Note => (&mut top, "bringNote"),
            MenuAct::Stick => (&mut top, "throwStick"),
            MenuAct::Tidy => (&mut top, "tidy"),
            MenuAct::Crumbs => (&mut toys, "toy/crumbs"),
            MenuAct::Laser => (&mut toys, "toy/laser"),
            MenuAct::Ball => (&mut toys, "toy/ball"),
            MenuAct::Cage => (&mut toys, "toy/cage"),
            MenuAct::Sound => (&mut rest, if sound { "soundOff" } else { "soundOn" }),
            MenuAct::Settings => (&mut rest, "settings"),
            MenuAct::Quit => (&mut rest, "quit"),
        };
        place.push(Entry::Act(*act, words.text(name)));
    }
    if !toys.is_empty() {
        top.push(Entry::Group(words.text("toys"), toys));
    }
    if !top.is_empty() {
        top.push(Entry::Line);
    }
    top.extend(rest);
    top
}

fn sit() -> Outcome<TrayIcon> {
    let picture = image::load_from_memory(PICTURE).map_err(text)?.into_rgba8();
    let (width, height) = picture.dimensions();
    let icon = Icon::from_rgba(picture.into_raw(), width, height).map_err(text)?;
    // On a Mac a click on such an icon always opens its menu.
    let clicks = cfg!(target_os = "macos");
    TrayIconBuilder::new().with_icon(icon).with_tooltip(NAME).with_menu_on_left_click(clicks).build().map_err(text)
}

fn menu(entries: &[Entry]) -> Outcome<Menu> {
    let menu = Menu::new();
    for entry in entries {
        match entry {
            Entry::Act(act, label) => menu.append(&item(*act, label)),
            Entry::Line => menu.append(&PredefinedMenuItem::separator()),
            Entry::Group(label, inside) => {
                let group = Submenu::new(label, true);
                for entry in inside {
                    if let Entry::Act(act, label) = entry {
                        group.append(&item(*act, label)).map_err(text)?;
                    }
                }
                menu.append(&group)
            }
        }
        .map_err(text)?;
    }
    Ok(menu)
}

fn item(act: MenuAct, label: &str) -> MenuItem {
    MenuItem::with_id(json!(act).as_str().unwrap_or_default(), label, true, None)
}

fn lay_out(icon: &TrayIcon, entries: &[Entry]) {
    match menu(entries) {
        Ok(menu) => icon.set_menu(Some(Box::new(menu))),
        Err(e) => eprintln!("the menu beside the clock: {e}"),
    }
}

#[cfg(not(windows))]
struct Seat(TrayIcon);

#[cfg(not(windows))]
impl Seat {
    fn take() -> Outcome<Self> {
        sit().map(Self)
    }

    fn show(&self, entries: Vec<Entry>) {
        lay_out(&self.0, &entries);
    }
}

/// An open menu keeps its thread busy, and on the one of the event loop the goose would stand still meanwhile.
#[cfg(windows)]
struct Seat {
    offers: std::sync::mpsc::Sender<Vec<Entry>>,
    thread: u32,
    running: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
impl Seat {
    fn take() -> Outcome<Self> {
        use std::sync::mpsc::channel;

        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG, TranslateMessage};

        let (offers, offered) = channel::<Vec<Entry>>();
        let (tell, told) = channel();
        let running = std::thread::spawn(move || {
            let icon = match sit() {
                Ok(icon) => icon,
                Err(e) => return drop(tell.send(Err(e))),
            };
            let _ = tell.send(Ok(unsafe { GetCurrentThreadId() }));
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) } > 0 {
                if let Some(entries) = offered.try_iter().last() {
                    lay_out(&icon, &entries);
                }
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
        });
        let thread = told.recv().map_err(text)??;
        Ok(Self { offers, thread, running: Some(running) })
    }

    fn show(&self, entries: Vec<Entry>) {
        let _ = self.offers.send(entries);
        self.wake(windows_sys::Win32::UI::WindowsAndMessaging::WM_NULL);
    }

    fn wake(&self, message: u32) {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(self.thread, message, 0, 0) };
    }
}

// An icon whose program is gone stays there until the pointer passes over it.
#[cfg(windows)]
impl Drop for Seat {
    fn drop(&mut self) {
        self.wake(windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT);
        if let Some(running) = self.running.take() {
            let _ = running.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [MenuAct; 12] = [
        MenuAct::Ask,
        MenuAct::Meme,
        MenuAct::Note,
        MenuAct::Stick,
        MenuAct::Tidy,
        MenuAct::Crumbs,
        MenuAct::Laser,
        MenuAct::Ball,
        MenuAct::Cage,
        MenuAct::Sound,
        MenuAct::Settings,
        MenuAct::Quit,
    ];

    fn labels(entries: &[Entry]) -> Vec<String> {
        let label = |entry: &Entry| match entry {
            Entry::Act(_, label) => vec![label.clone()],
            Entry::Line => vec!["line".into()],
            Entry::Group(label, inside) => vec![format!("{label}: {}", labels(inside).join(", "))],
        };
        entries.iter().flat_map(label).collect()
    }

    #[test]
    fn tasks_come_first_and_the_toys_have_a_menu_of_their_own() {
        let english = Words::of(&json!({ "language": "en" }));
        let acts = [MenuAct::Ask, MenuAct::Tidy, MenuAct::Laser, MenuAct::Ball, MenuAct::Sound, MenuAct::Settings, MenuAct::Quit];
        let expected = ["New task", "Tidy up", "Toys: Laser pointer, Ball", "line", "Sound off", "Settings", "Quit"];
        assert_eq!(labels(&entries(&acts, true, &english)), expected);
        assert_eq!(labels(&entries(&acts[4..], false, &english)), ["Sound on", "Settings", "Quit"]);
    }

    #[test]
    fn every_language_has_a_label_for_everything() {
        for words in Words::all() {
            let labels = labels(&entries(&ALL, true, &words));
            assert!(labels.iter().all(|label| !label.is_empty() && !label.contains(": ,") && !label.starts_with(':')), "{labels:?}");
        }
    }

    #[test]
    fn an_entry_goes_by_the_name_of_what_it_does() {
        for act in ALL {
            assert_eq!(from_value::<MenuAct>(json!(item(act, "").id().0)).ok(), Some(act));
        }
    }
}
