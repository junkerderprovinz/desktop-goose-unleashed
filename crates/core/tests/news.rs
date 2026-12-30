//! How she brings the news of a feed.

use std::collections::HashMap;

use goose_core::kurbo::Size;
use goose_core::{Effect, Feed, Font, Goose, Input, Moment, Notice, Start, Typesetter};
use serde_json::json;

struct Ruler;

impl Typesetter for Ruler {
    fn measure(&mut self, _: &str, _: Font, _: f64, _: bool) -> Size {
        Size::new(120., 20.)
    }
}

fn at(second: f64) -> Moment {
    Moment { unix: 1e12 + second * 1000., midnight: 1e12 - 43_200_000., minute: 720, weekday: 3, month: 3, day: 14, idle: None }
}

fn goose() -> Goose {
    Goose::new(Start {
        size: Size::new(1920., 1080.),
        settings: serde_json::from_value(json!({ "helper": "goose", "mode": "quiet", "feeds": [{ "id": 4, "client": "feed" }] })).unwrap(),
        words: include_str!("../../../src/words/en.json").into(),
        moment: at(0.),
        memory: HashMap::new(),
        letters: Box::new(Ruler),
        real_pointer: false,
        moves_windows: true,
        copies_screen: true,
        can_quit: false,
        demo: false,
        seed: 7,
    })
}

fn feed(link: Option<&str>, ids: &[&str], again: f64) -> Input {
    let notice =
        |id: &&str| Notice { id: id.to_string(), title: "BombVault waits for you".into(), link: link.map(Into::into), ..Notice::default() };
    Input::Feeds(vec![Feed { id: 4.into(), source: "Sir Booh".into(), notices: ids.iter().map(notice).collect(), again }])
}

/// Everything she does after a click on one of the two buttons, counted from the left.
fn click(goose: &mut Goose, link: Option<&str>, button: usize) -> Vec<Effect> {
    goose.input(feed(link, &[], 0.));
    goose.input(feed(link, &["a"], 0.));
    goose.input(Input::Clock(at(20.)));
    goose.step(16.);
    // The buttons of the bubble come first.
    let at = goose.reach()[button].center();
    goose.input(Input::Press(at));
    goose.input(Input::Release(at));
    (0..10).flat_map(|_| goose.step(16.)).collect()
}

/// How many feeds she wants to see again.
fn reads(goose: &mut Goose) -> usize {
    goose.step(16.).iter().map(|e| if let Effect::Feeds(feeds) = e { feeds.len() } else { 0 }).sum()
}

#[test]
fn a_feed_in_a_hurry_is_read_sooner_but_not_all_the_time() {
    let mut goose = goose();
    assert_eq!(reads(&mut goose), 1);
    goose.input(feed(None, &[], 1.));
    goose.input(Input::Clock(at(14.)));
    assert_eq!(reads(&mut goose), 0);
    goose.input(Input::Clock(at(16.)));
    assert_eq!(reads(&mut goose), 1);
}

#[test]
fn she_reads_the_feeds_at_the_start_and_every_five_minutes() {
    let mut goose = goose();
    assert_eq!(reads(&mut goose), 1);
    goose.input(Input::Clock(at(200.)));
    assert_eq!(reads(&mut goose), 0);
    goose.input(Input::Clock(at(301.)));
    assert_eq!(reads(&mut goose), 1);
}

#[test]
fn a_click_on_the_first_button_opens_the_page() {
    let url = "https://example.com/board";
    let done = click(&mut goose(), Some(url), 0);
    assert!(done.contains(&Effect::OpenLink(url.into())));
}

#[test]
fn later_opens_nothing() {
    let done = click(&mut goose(), Some("https://example.com/board"), 1);
    assert!(!done.iter().any(|e| matches!(e, Effect::OpenLink(_))));
}

#[test]
fn an_entry_without_a_page_opens_nothing() {
    let done = click(&mut goose(), None, 0);
    assert!(!done.iter().any(|e| matches!(e, Effect::OpenLink(_))));
}
