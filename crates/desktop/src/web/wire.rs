//! What the goose and her web windows say to each other, one line of JSON each.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A web window, by the name behind `--window`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Settings,
    Panel,
    Picker,
    Menu,
    /// Never seen. It hands over what the pages of 1.0 stored in the web view.
    Handover,
}

impl Kind {
    const NAMES: [(Self, &str); 5] = [
        (Self::Settings, "settings"),
        (Self::Panel, "panel"),
        (Self::Picker, "picker"),
        (Self::Menu, "menu"),
        (Self::Handover, "handover"),
    ];

    pub fn name(self) -> &'static str {
        Self::NAMES.iter().find(|(kind, _)| *kind == self).unwrap().1
    }

    pub fn of(name: &str) -> Option<Self> {
        Some(Self::NAMES.iter().find(|(_, own)| *own == name)?.0)
    }
}

/// A place on the desktop in pixels, and how many of them a pixel of the page takes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// From the goose to a window.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Order {
    /// Always the first one. The window opens with these settings.
    Open {
        title: String,
        settings: Value,
    },
    /// Moves the window there. One that was not to be seen comes up, with or without the focus.
    Place {
        at: Place,
        focus: bool,
    },
    /// Clicks on the window go to whatever lies below, or stay there.
    LetThrough(bool),
    Hide,
    Front,
    Title(String),
    /// The `theme` of the settings, for the title bar.
    Theme(Value),
    /// Something happened that the page listens for.
    Event {
        name: String,
        payload: Value,
    },
    /// The answer to the [`Ask`] with this id.
    Reply {
        id: u64,
        answer: Result<Value, String>,
    },
}

/// Something the page in a window calls for.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Ask {
    pub id: u64,
    pub name: String,
    pub args: Value,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_order_fits_on_a_line() {
        let orders = [
            Order::Open { title: "Settings".into(), settings: json!({ "note": "two\nlines" }) },
            Order::Place { at: Place { x: -5, y: 7, width: 440, height: 300, scale: 1.25 }, focus: true },
            Order::LetThrough(true),
            Order::Hide,
            Order::Front,
            Order::Title("Einstellungen".into()),
            Order::Theme("dark".into()),
            Order::Event { name: "update".into(), payload: json!({ "kind": "checking" }) },
            Order::Reply { id: 3, answer: Err("no".into()) },
        ];
        for order in orders {
            let line = serde_json::to_string(&order).unwrap();
            assert!(!line.contains('\n'));
            assert_eq!(serde_json::from_str::<Order>(&line).unwrap(), order);
        }
    }

    #[test]
    fn windows_go_by_their_names() {
        for (kind, name) in Kind::NAMES {
            assert_eq!((kind.name(), Kind::of(name)), (name, Some(kind)));
        }
        assert_eq!(Kind::of("main"), None);
    }
}
