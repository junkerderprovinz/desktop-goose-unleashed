//! Follows the feeds she was given and picks out what is new in them.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::shell::{Effect, Feed, Letter, LetterView, Notice};
use crate::world::World;

const MINUTE: f64 = 60_000.;
const REFRESH: f64 = 5. * MINUTE;
/// No feed is read more often than this, whatever it says.
const SOONEST: f64 = 15_000.;
const LATER: f64 = 10. * MINUTE;
/// After a night off she brings the latest and not everything.
const MOST: usize = 5;
/// An entry can drop out of its feed for a moment, so she remembers more than what is in there.
const REMEMBERED: usize = 500;
const NEWS: &str = "goose-news";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
    feed: String,
    source: String,
    notice: Notice,
    /// She says nothing of it before.
    from: f64,
}

impl Item {
    /// What `teller` says about it. News of their own need no name in front.
    pub fn text(&self, teller: &str) -> String {
        if self.source.is_empty() || self.source == teller {
            self.notice.title.clone()
        } else {
            format!("{}: {}", self.source, self.notice.title)
        }
    }

    pub fn link(&self) -> Option<&str> {
        self.notice.link.as_deref()
    }

    pub fn letter(&self) -> Option<&Letter> {
        self.notice.letter.as_ref()
    }

    pub fn view(&self, state: &'static str) -> LetterView {
        let text = self.letter().map(|l| l.text.clone()).unwrap_or_default();
        LetterView { from: self.source.clone(), title: self.notice.title.clone(), text, state }
    }
}

#[derive(Default)]
pub(crate) struct News {
    feeds: Vec<Value>,
    /// When each of them is worth another look.
    due: HashMap<String, f64>,
    waiting: Vec<Item>,
    /// The entries of each feed that need no word any more.
    known: BTreeMap<String, Vec<String>>,
    kept: String,
}

impl News {
    pub fn new(memory: &HashMap<String, String>) -> Self {
        let mut news = Self::default();
        news.recall(memory);
        news
    }

    /// Drops what somebody else has said by now, but not what was put off here.
    pub fn recall(&mut self, memory: &HashMap<String, String>) {
        let known: BTreeMap<_, Vec<String>> = memory.get(NEWS).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
        let before = std::mem::replace(&mut self.known, known);
        let knows = |known: &BTreeMap<String, Vec<String>>, w: &Item| known.get(&w.feed).is_some_and(|ids| ids.contains(&w.notice.id));
        self.waiting.retain(|w| knows(&before, w) || !knows(&self.known, w));
        self.kept.clear();
    }

    fn take(&mut self, feed: Feed, now: f64) {
        let Feed { id, source, notices, again } = feed;
        let id = id.to_string();
        if again > 0. {
            self.due.insert(id.clone(), now + (again * 1000.).clamp(SOONEST, REFRESH));
        }
        let there = |known: &str| notices.iter().any(|n| n.id == known);
        self.waiting.retain(|w| w.feed != id || there(&w.notice.id));
        let Some(known) = self.known.get_mut(&id) else {
            self.known.insert(id, notices.into_iter().map(|n| n.id).collect());
            return;
        };
        let mut spare = known.len().saturating_sub(REMEMBERED);
        known.retain(|old| {
            let drop = spare > 0 && !there(old);
            spare -= usize::from(drop);
            !drop
        });
        let waiting = &self.waiting;
        let is_new = |n: &Notice| !known.contains(&n.id) && !waiting.iter().any(|w| w.feed == id && w.notice.id == n.id);
        let mut new: Vec<_> = notices.into_iter().filter(is_new).collect();
        known.extend(new.drain(MOST.min(new.len())..).map(|n| n.id));
        let item = |notice| Item { feed: id.clone(), source: source.clone(), notice, from: now };
        self.waiting.extend(new.into_iter().rev().map(item));
    }

    pub fn next(&mut self, now: f64) -> Option<Item> {
        let at = self.waiting.iter().position(|w| w.from <= now)?;
        let item = self.waiting.remove(at);
        let known = self.known.entry(item.feed.clone()).or_default();
        if !known.contains(&item.notice.id) {
            known.push(item.notice.id.clone());
        }
        Some(item)
    }

    pub fn later(&mut self, item: Item, now: f64) {
        self.waiting.push(Item { from: now + LATER, ..item });
    }
}

/// How a feed is told apart from the others.
fn key(feed: &Value) -> String {
    feed["id"].to_string()
}

impl World {
    /// The feeds came in, without those nobody could read.
    pub(crate) fn hear(&mut self, feeds: Vec<Feed>) {
        let now = self.moment.unix;
        for feed in feeds {
            self.news.take(feed, now);
        }
        self.remember_news();
    }

    pub(crate) fn remember_news(&mut self) {
        let value = serde_json::to_string(&self.news.known).unwrap();
        if value != self.news.kept {
            self.news.kept.clone_from(&value);
            self.effects.push(Effect::Keep { key: NEWS, value });
        }
    }

    pub(crate) fn read_feeds(&mut self) {
        let now = self.moment.unix;
        if self.news.feeds != self.settings.feeds {
            self.news.due.clear();
            let before = std::mem::replace(&mut self.news.feeds, self.settings.feeds.clone());
            let now = &self.news.feeds;
            // Behind another address everything would be new.
            let stays = |id: &String| {
                let feed = now.iter().find(|feed| key(feed) == *id);
                feed.is_some() && before.iter().find(|old| key(old) == *id).is_none_or(|old| Some(old) == feed)
            };
            self.news.known.retain(|id, _| stays(id));
            self.news.waiting.retain(|w| stays(&w.feed));
        }
        let due = &mut self.news.due;
        let is_due = |feed: &&Value| due.get(&key(feed)).is_none_or(|at| *at <= now);
        let feeds: Vec<_> = self.settings.feeds.iter().filter(is_due).cloned().collect();
        if feeds.is_empty() {
            return;
        }
        due.extend(feeds.iter().map(|feed| (key(feed), now + REFRESH)));
        self.effects.push(Effect::Feeds(feeds));
    }

    /// Sends the word back that goes with a letter.
    pub(crate) fn write_back(&mut self, item: &Item, note: String) {
        let feed = self.settings.feeds.iter().find(|feed| key(feed) == item.feed);
        if let (Some(feed), Some(letter)) = (feed, item.letter()) {
            let (feed, to) = (feed.clone(), letter.reply.clone());
            self.effects.push(Effect::Reply { feed, to, note });
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::goose::tests::{goose, settings};
    use crate::shell::Input;

    fn feed(ids: &[&str]) -> Feed {
        let notice = |id: &&str| Notice { id: id.to_string(), title: format!("about {id}"), ..Notice::default() };
        Feed { id: 1.into(), source: "Pond".into(), notices: ids.iter().map(notice).collect(), again: 0. }
    }

    #[test]
    fn news_from_the_helper_come_without_a_name_in_front() {
        let item = |source: &str| Item { feed: "1".into(), source: source.into(), notice: feed(&["corn"]).notices.remove(0), from: 0. };
        assert_eq!(item("Pond").text("Sir Booh"), "Pond: about corn");
        assert_eq!(item("Sir Booh").text("Sir Booh"), "about corn");
        assert_eq!(item("").text("Sir Booh"), "about corn");
    }

    fn said(news: &mut News, now: f64) -> Vec<String> {
        std::iter::from_fn(|| news.next(now)).map(|item| item.notice.id).collect()
    }

    #[test]
    fn what_is_in_a_feed_on_the_first_reading_is_no_news() {
        let mut news = News::default();
        news.take(feed(&["b", "a"]), 0.);
        assert_eq!(news.next(0.), None);
    }

    #[test]
    fn a_new_entry_is_said_once_and_the_oldest_first() {
        let mut news = News::default();
        news.take(feed(&["a"]), 0.);
        news.take(feed(&["c", "b", "a"]), 1.);
        news.take(feed(&["c", "b", "a"]), 2.);
        assert_eq!(said(&mut news, 2.), ["b", "c"]);
        news.take(feed(&["c", "b", "a"]), 3.);
        assert_eq!(news.next(3.), None);
    }

    #[test]
    fn she_knows_after_a_restart_what_she_has_said() {
        let mut news = News::default();
        news.take(feed(&["a"]), 0.);
        news.take(feed(&["c", "b", "a"]), 1.);
        news.next(1.);
        let memory = [(NEWS.to_string(), serde_json::to_string(&news.known).unwrap())].into();
        let mut news = News::new(&memory);
        news.take(feed(&["c", "b", "a"]), 2.);
        assert_eq!(said(&mut news, 2.), ["c"]);
    }

    #[test]
    fn what_another_page_has_said_is_no_news_but_what_was_put_off_here_comes_back() {
        let mut news = News::default();
        news.take(feed(&[]), 0.);
        news.take(feed(&["c", "b", "a"]), 0.);
        let first = news.next(0.).unwrap();
        news.later(first, 0.);
        let known = serde_json::json!({ "1": ["a", "b"] }).to_string();
        news.recall(&[(NEWS.to_string(), known)].into());
        assert_eq!(said(&mut news, LATER), ["c", "a"]);
    }

    #[test]
    fn an_entry_taken_back_before_she_said_it_is_forgotten() {
        let mut news = News::default();
        news.take(feed(&[]), 0.);
        news.take(feed(&["a"]), 1.);
        news.take(feed(&[]), 2.);
        assert_eq!(news.next(2.), None);
    }

    #[test]
    fn an_entry_that_was_gone_for_a_moment_is_not_said_again() {
        let mut news = News::default();
        news.take(feed(&["a"]), 0.);
        news.take(feed(&[]), 1.);
        news.take(feed(&["a"]), 2.);
        assert_eq!(news.next(2.), None);
    }

    #[test]
    fn of_many_new_entries_only_the_latest_are_said() {
        let mut news = News::default();
        news.take(feed(&[]), 0.);
        news.take(feed(&["g", "f", "e", "d", "c", "b", "a"]), 1.);
        assert_eq!(said(&mut news, 1.), ["c", "d", "e", "f", "g"]);
        news.take(feed(&["g", "f", "e", "d", "c", "b", "a"]), 2.);
        assert_eq!(news.next(2.), None);
    }

    #[test]
    fn later_brings_an_entry_back_unless_it_is_gone_by_then() {
        let mut news = News::default();
        news.take(feed(&[]), 0.);
        news.take(feed(&["b", "a"]), 0.);
        for _ in 0..2 {
            let item = news.next(0.).unwrap();
            news.later(item, 0.);
        }
        assert_eq!(news.next(LATER - 1.), None);
        news.take(feed(&["b"]), 1.);
        assert_eq!(said(&mut news, LATER), ["b"]);
    }

    #[test]
    fn she_does_not_remember_more_than_she_needs() {
        let mut news = News::default();
        news.take(feed(&["a"]), 0.);
        for i in 0..REMEMBERED + 20 {
            news.take(feed(&["a", &format!("n{i}")]), 0.);
            said(&mut news, 0.);
        }
        news.take(feed(&["a"]), 0.);
        let known = &news.known["1"];
        assert_eq!(known.len(), REMEMBERED);
        assert!(known.contains(&"a".to_string()));
    }

    #[test]
    fn a_feed_with_another_address_starts_afresh() {
        let from = |url: &str| json!({ "mode": "quiet", "feeds": [{ "id": 1, "url": url }] });
        let mut goose = goose(from("https://example.com/a"));
        goose.input(Input::Feeds(vec![feed(&["a"])]));
        goose.input(Input::Settings(Box::new(settings(from("https://example.com/b")))));
        goose.input(Input::Feeds(vec![feed(&["x", "y"])]));
        assert_eq!(goose.play.with(|w| w.news.next(w.moment.unix)), None);
        goose.input(Input::Feeds(vec![feed(&["z", "x", "y"])]));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix)).is_some());
    }
}
