//! Follows the feeds she was given and picks out what is new in them.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use crate::shell::{Effect, Feed, Notice};
use crate::world::World;

const MINUTE: f64 = 60_000.;
const REFRESH: f64 = 5. * MINUTE;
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
    pub fn text(&self) -> String {
        if self.source.is_empty() { self.notice.title.clone() } else { format!("{}: {}", self.source, self.notice.title) }
    }

    pub fn link(&self) -> Option<&str> {
        self.notice.link.as_deref()
    }
}

#[derive(Default)]
pub(crate) struct News {
    read: f64,
    feeds: Vec<Value>,
    waiting: Vec<Item>,
    /// The entries of each feed that need no word any more.
    known: BTreeMap<String, Vec<String>>,
    kept: String,
}

impl News {
    pub fn new(memory: &HashMap<String, String>) -> Self {
        let known = memory.get(NEWS).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
        Self { known, ..Self::default() }
    }

    fn take(&mut self, feed: Feed, now: f64) {
        let Feed { id, source, notices } = feed;
        let id = id.to_string();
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
        let changed = self.news.feeds != self.settings.feeds;
        if !changed && now - self.news.read < REFRESH {
            return;
        }
        self.news.read = now;
        if changed {
            self.news.feeds.clone_from(&self.settings.feeds);
            let ids: Vec<_> = self.settings.feeds.iter().map(|f| f["id"].to_string()).collect();
            self.news.known.retain(|id, _| ids.contains(id));
            self.news.waiting.retain(|w| ids.contains(&w.feed));
        }
        if !self.settings.feeds.is_empty() {
            self.effects.push(Effect::Feeds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(ids: &[&str]) -> Feed {
        let notice = |id: &&str| Notice { id: id.to_string(), title: format!("about {id}"), link: None };
        Feed { id: 1.into(), source: "Pond".into(), notices: ids.iter().map(notice).collect() }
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
    fn an_entry_says_where_it_comes_from() {
        let mut news = News::default();
        news.take(feed(&[]), 0.);
        news.take(feed(&["a"]), 0.);
        let item = news.next(0.).unwrap();
        assert_eq!(item.text(), "Pond: about a");
        assert_eq!(Item { source: String::new(), ..item }.text(), "about a");
    }
}
