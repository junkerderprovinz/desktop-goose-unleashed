//! What the panel shows before somebody says yes.

use std::collections::HashMap;

use goose_core::kurbo::Size;
use goose_core::{Brain, Effect, Font, Goose, Input, Moment, PanelAct, Question, Start, Typesetter};
use serde_json::{Value, json};

struct Ruler;

impl Typesetter for Ruler {
    fn measure(&mut self, _: &str, _: Font, _: f64, _: bool) -> Size {
        Size::new(200., 20.)
    }
}

fn question(action: Value) -> Question {
    let mut goose = Goose::new(Start {
        size: Size::new(1920., 1080.),
        settings: serde_json::from_value(json!({ "helper": "goose" })).unwrap(),
        words: include_str!("../../../src/words/en.json").into(),
        moment: Moment { unix: 1e12, midnight: 1e12 - 43_200_000., minute: 720, weekday: 3, month: 3, day: 14 },
        memory: HashMap::new(),
        letters: Box::new(Ruler),
        real_pointer: false,
        demo: false,
        seed: 7,
    });
    let her = goose.reach()[0].center();
    goose.input(Input::Press(her));
    goose.input(Input::Release(her));
    goose.input(Input::Panel(PanelAct::Send { text: "Tidy up".into() }));
    goose.input(Input::Brain(Brain::Confirm("7".into(), action)));
    let shown = goose.step(16.).into_iter().rev().find_map(|effect| match effect {
        Effect::Panel(view) => view,
        _ => None,
    });
    shown.and_then(|view| view.confirm).expect("a question in the panel")
}

#[test]
fn it_names_the_whole_path_and_not_only_the_file() {
    let write = json!({ "tool": "Write", "input": { "file_path": "/etc/cron.d/list.txt", "content": "milk" } });
    assert_eq!(question(write).path.as_deref(), Some("/etc/cron.d/list.txt"));
    let titled = json!({ "title": "Edit", "path": "/etc/hosts", "detail": "x" });
    assert_eq!(question(titled).path.as_deref(), Some("/etc/hosts"));
}

#[test]
fn it_shows_the_whole_address_of_a_page() {
    let url = "https://example.com/?q=secret";
    let fetch = json!({ "tool": "WebFetch", "input": { "url": url } });
    assert_eq!(question(fetch).detail.as_deref(), Some(url));
}

#[test]
fn it_shows_everything_an_unknown_tool_gets() {
    let send = json!({ "tool": "mcp__mail__send", "input": { "to": "someone@example.com" } });
    assert!(question(send).detail.unwrap().contains(r#""to": "someone@example.com""#));
}

#[test]
fn what_she_does_in_a_window_is_said_in_words_whichever_way_the_brain_names_it() {
    let input = json!({ "text": "milk", "look": true });
    let typing = question(json!({ "tool": "mcp__knightsight__type", "input": input }));
    assert_eq!((typing.label.as_str(), typing.detail.as_deref()), ("Typing into a window", Some("milk")));
    for title in ["knightsight: type", "knightsight_type", "type (knightsight MCP Server)", "Tool: knightsight/type"] {
        let asked = question(json!({ "title": title, "detail": input.to_string() }));
        assert_eq!((asked.label.as_str(), asked.detail.as_deref()), ("Typing into a window", Some("milk")), "{title}");
    }
    let keys = question(json!({ "title": "knightsight: key", "detail": "keys: ctrl+s" }));
    assert_eq!((keys.label.as_str(), keys.detail.as_deref()), ("Pressing keys in a window", Some("keys: ctrl+s")));
    let click = question(json!({ "tool": "mcp__knightsight__click", "input": { "ref": "e12" } }));
    assert_eq!((click.label.as_str(), click.detail), ("Clicking in a window", None));
}

#[test]
fn a_tool_that_only_mentions_the_windows_keeps_its_own_title() {
    for title in ["Type notes about knightsight", "knightsight: steps", "other: click"] {
        assert_eq!(question(json!({ "title": title, "detail": "x" })).label, title);
    }
}
