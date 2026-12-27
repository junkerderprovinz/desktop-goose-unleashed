//! Keeps an eye on the time and speaks up when something is due.

use std::collections::HashMap;

use serde_json::Value;

use crate::figure::Act;
use crate::mind::held;
use crate::news::Item;
use crate::script::next_frame;
use crate::settings::{Settings, minutes_of};
use crate::shell::{Effect, Event, Moment};
use crate::world::{Play, World};
use crate::{bubble::Bubble, pranks::scraps};

const MINUTE: f64 = 60_000.;
const DAY: f64 = 24. * 60. * MINUTE;
const LOOK: f64 = 15_000.;
const REFRESH: f64 = 10. * MINUTE;
/// So long away from the pointer counts as having been up.
const REST: f64 = 5. * MINUTE;
const WATER: f64 = 60. * MINUTE;
const SITTING: f64 = 90. * MINUTE;
const TOLD: &str = "goose-told";

#[derive(Clone, Debug, PartialEq)]
enum Due {
    Event { title: String, start: f64 },
    Digest,
    Home,
    Breaks,
    Water,
    News(Item),
}

#[derive(Default)]
pub(crate) struct Watch {
    since: f64,
    /// When somebody last sat down, and last moved the pointer.
    sitting: f64,
    moved: f64,
    pointer: kurbo::Point,
    looked: f64,
    read: f64,
    calendars: Vec<Value>,
    events: Vec<Event>,
    /// What she has said, and when.
    told: HashMap<String, f64>,
}

impl Watch {
    pub fn new(now: f64, pointer: kurbo::Point, memory: &HashMap<String, String>) -> Self {
        let told = memory.get(TOLD).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
        Self { since: now, sitting: now, moved: now, pointer, told, ..Self::default() }
    }

    /// The first thing worth a word right now, with the key it goes by in `told`.
    fn due(&self, m: &Moment, settings: &Settings) -> Option<(String, Due)> {
        let now = m.unix;
        let told = |key: &str| self.told.get(key).copied();
        let event = self.events.iter().find_map(|e| {
            let key = format!("event {}", e.id);
            let soon = !e.all_day && now < e.start && now >= e.start - settings.lead * MINUTE;
            (soon && told(&key).is_none()).then(|| (key, Due::Event { title: e.title.clone(), start: e.start }))
        });
        // Whoever starts the computer in the afternoon needs no plan for the morning.
        let daily = |on: bool, name: &str, time: &str, hours: u32, due: Due| {
            let start = minutes_of(time)?;
            let key = format!("{name} {}", m.midnight);
            let on = on && told(&key).is_none() && m.minute >= start && m.minute < start + hours * 60;
            on.then_some((key, due))
        };
        let lately = |key: &str, from: f64, span: f64| now - told(key).unwrap_or(0.).max(from) < span;
        event
            .or_else(|| daily(settings.digest, "digest", &settings.digest_at, 4, Due::Digest))
            .or_else(|| daily(settings.home, "home", &settings.home_at, 2, Due::Home))
            .or_else(|| (settings.breaks && !lately("breaks", self.sitting, SITTING)).then(|| ("breaks".into(), Due::Breaks)))
            .or_else(|| (settings.water && !lately("water", self.since, WATER)).then(|| ("water".into(), Due::Water)))
    }
}

impl World {
    /// Appointments came in.
    pub(crate) fn agenda(&mut self, events: Vec<Event>, complete: bool) {
        // A calendar out of reach for a moment must not make her forget the day.
        let known = if complete { vec![] } else { std::mem::take(&mut self.watch.events) };
        let kept = known.into_iter().filter(|old| events.iter().all(|new| new.id != old.id)).collect::<Vec<_>>();
        self.watch.events = kept.into_iter().chain(events).collect();
    }

    pub(crate) fn read_calendars(&mut self) {
        let now = self.moment.unix;
        let changed = self.watch.calendars != self.settings.calendars;
        if !changed && now - self.watch.read < REFRESH {
            return;
        }
        self.watch.read = now;
        self.watch.calendars.clone_from(&self.settings.calendars);
        if self.settings.calendars.is_empty() {
            self.watch.events.clear();
        } else {
            let from = self.moment.midnight;
            self.effects.push(Effect::Agenda { from, to: from + 2. * DAY });
        }
    }

    fn today(&self) -> impl Iterator<Item = &Event> {
        let from = self.moment.midnight;
        self.watch.events.iter().filter(move |e| e.start < from + DAY && e.end > from)
    }
}

/// Looks at the clock and says what is due, unless this is a bad moment. Then it stays due.
pub(crate) fn look(play: &Play) {
    let due = play.with(|w| {
        w.read_calendars();
        w.read_feeds();
        let now = w.moment.unix;
        let watch = &mut w.watch;
        if w.pointer != watch.pointer {
            if now - watch.moved > REST {
                watch.sitting = now;
            }
            (watch.pointer, watch.moved) = (w.pointer, now);
        }
        if now - watch.looked < LOOK {
            return None;
        }
        watch.looked = now;
        let taken = w.errand.as_ref().is_some_and(|e| e.waiting || e.held.is_some());
        if w.who.is_none() || w.open || w.aside || w.drag.is_some() || taken {
            return None;
        }
        let Some((key, due)) = w.watch.due(&w.moment, &w.settings) else {
            let item = w.news.next(now)?;
            w.remember_news();
            return Some(Due::News(item));
        };
        w.watch.told.insert(key, now);
        w.watch.told.retain(|_, at| now - *at < 2. * DAY);
        let value = serde_json::to_string(&w.watch.told).unwrap();
        w.effects.push(Effect::Keep { key: TOLD, value });
        Some(due)
    });
    match due {
        Some(Due::Event { title, start }) => remind(play, title, start),
        Some(Due::Digest) => bring_plan(play),
        Some(Due::Home) => {
            let (line, going, later, nag) = play.with(|w| (w.deal_text("homeLines"), w.text("going"), w.text("later"), w.text("nag")));
            play.sound("horn");
            insist(play, line, [(going, String::new()), (later, nag)], |_, _| {});
        }
        Some(Due::Breaks) => play.say("breakLines", 5000.),
        Some(Due::Water) => play.say("waterLines", 5000.),
        Some(Due::News(item)) => bring_news(play, item),
        None => {}
    }
}

/// She walks to the middle of the screen, or in quiet mode to her corner, and stays until somebody answers.
/// Every answer comes with what she says to it, and `then` hears which one it was.
pub(crate) fn insist(play: &Play, text: String, answers: [(String, String); 2], then: impl FnOnce(&Play, usize) + 'static) {
    play.drop_everything();
    let born = play.with(|w| {
        let labels = answers.each_ref().map(|(label, _)| label.clone());
        w.bubble = Some(Bubble::new(w, text, &labels));
        w.answered = None;
        w.now
    });
    play.perform(|play| async move {
        let place = play.with(|w| {
            w.errand.as_mut().unwrap().waiting = true;
            if w.quiet() {
                return w.corner();
            }
            let x = held((w.size.width - w.width()) / 2., 20., w.size.width - w.width() - 20.);
            kurbo::Point::new(x, w.size.height * 0.62)
        });
        play.walk_to(place).await;
        // Once there she honks, and Sir Booh waves until somebody answers.
        play.act(Act::Honk, Some(2600.));
        std::future::pending().await
    });
    // Carrying her somewhere else ends the walk, but the question stands.
    let me = play.clone();
    play.aside(async move {
        let picked = loop {
            next_frame().await;
            if me.with(|w| w.bubble.as_ref().is_none_or(|b| b.born != born)) {
                return;
            }
            if let Some(picked) = me.with(|w| w.answered.take()) {
                break picked;
            }
        };
        me.drop_everything();
        me.with(|w| {
            w.bubble = None;
            let reply = &answers[picked].1;
            if !reply.is_empty() {
                w.shout(reply.as_str(), 1800.);
            }
            w.g.target = w.quiet().then(|| w.corner());
        });
        then(&me, picked);
    });
}

pub(crate) fn remind(play: &Play, title: String, start: f64) {
    if play.with(|w| w.who.is_none() || w.open || w.aside) {
        return again(play, MINUTE, title, start);
    }
    let (text, answers, stubborn) = play.with(|w| {
        let min = ((start - w.moment.unix) / MINUTE).ceil();
        let what = if title.is_empty() { w.text("untitled") } else { title.clone() };
        let key = if min > 1. {
            "reminder"
        } else if min == 1. {
            "reminderSoon"
        } else {
            "reminderNow"
        };
        let text = w.words.text(key, &[("min", &min.to_string()), ("what", &what)]);
        let stubborn = w.settings.stubborn;
        let nag = if stubborn { w.text("nag") } else { String::new() };
        (text, [(w.text("coming"), String::new()), (w.text("later"), nag)], stubborn)
    });
    play.sound("horn");
    insist(play, text, answers, move |play, picked| {
        if picked == 1 && stubborn {
            again(play, 5. * MINUTE, title, start);
        }
    });
}

fn again(play: &Play, ms: f64, title: String, start: f64) {
    let me = play.clone();
    play.aside(async move {
        me.wait(ms).await;
        remind(&me, title, start);
    });
}

fn bring_plan(play: &Play) {
    play.drop_everything();
    let lines = play.with(|w| {
        let midnight = w.moment.midnight;
        let line = |e: &Event| {
            let minute = ((e.start - midnight) / MINUTE).rem_euclid(24. * 60.) as u32;
            let time = if e.all_day { String::new() } else { format!("{:02}:{:02}", minute / 60, minute % 60) };
            let title = if e.title.is_empty() { w.text("untitled") } else { e.title.clone() };
            (time, title)
        };
        w.today().map(line).collect::<Vec<_>>()
    });
    scraps::fetch(play, true, move |w| scraps::plan(w, lines));
}

fn bring_news(play: &Play, item: Item) {
    play.with(World::chime);
    if item.letter().is_some() {
        return play.open_letter(item);
    }
    let link = item.link().map(String::from);
    let first = if link.is_some() { "open" } else { "gotIt" };
    let (text, answers) = play.with(|w| {
        let teller = w.who.map(|who| w.settings.name(who)).unwrap_or_default();
        (item.text(teller), [(w.text(first), String::new()), (w.text("later"), String::new())])
    });
    insist(play, text, answers, |play, picked| {
        play.with(|w| match link {
            _ if picked == 1 => w.news.later(item, w.moment.unix),
            Some(link) => w.effects.push(Effect::OpenLink(link)),
            None => {}
        });
    });
}

/// A new version lies in place and only waits for a restart.
pub(crate) fn molt(play: &Play) {
    if play.with(|w| w.who.is_none() || w.busy() || w.aside || w.drag.is_some()) {
        let me = play.clone();
        return play.aside(async move {
            me.wait(MINUTE).await;
            molt(&me);
        });
    }
    let (text, restart, later) = play.with(|w| (w.text("molted"), w.text("restart"), w.text("later")));
    play.sound("horn");
    insist(play, text, [(restart, String::new()), (later, String::new())], |play, picked| {
        if picked == 0 {
            play.with(|w| w.effects.push(Effect::Restart));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(minute: u32) -> Moment {
        Moment { unix: 1e12 + f64::from(minute) * MINUTE, midnight: 1e12, minute, ..Moment::default() }
    }

    fn watch() -> Watch {
        Watch::new(1e12, kurbo::Point::ZERO, &HashMap::new())
    }

    #[test]
    fn an_event_is_due_once_inside_its_lead_time() {
        let mut watch = watch();
        let event = |id: &str, all_day| Event { id: id.into(), start: at(600).unix, all_day, ..Event::default() };
        watch.events = vec![event("day", true), event("dentist", false)];
        let settings = Settings::default();
        assert_eq!(watch.due(&at(589), &settings), None);
        let (key, _) = watch.due(&at(590), &settings).unwrap();
        assert_eq!(key, "event dentist");
        watch.told.insert(key, 0.);
        assert_eq!(watch.due(&at(591), &settings), None);
    }

    #[test]
    fn an_event_that_has_started_is_no_longer_due() {
        let mut watch = watch();
        watch.events = vec![Event { id: "dentist".into(), start: at(600).unix, ..Event::default() }];
        let due = |minute| watch.due(&at(minute), &Settings::default()).is_some();
        assert_eq!((due(599), due(600)), (true, false));
    }

    #[test]
    fn nobody_gets_the_plan_for_the_morning_in_the_afternoon() {
        let settings = Settings { digest: true, ..Settings::default() };
        let due = |minute| watch().due(&at(minute), &settings).map(|(_, due)| due);
        assert_eq!((due(479), due(480), due(720)), (None, Some(Due::Digest), None));
    }

    #[test]
    fn water_and_breaks_come_back_after_their_time() {
        let settings = Settings { water: true, breaks: true, ..Settings::default() };
        let mut watch = watch();
        assert_eq!(watch.due(&at(59), &settings), None);
        assert_eq!(watch.due(&at(60), &settings).unwrap().1, Due::Water);
        watch.told.insert("water".into(), at(60).unix);
        assert_eq!(watch.due(&at(89), &settings), None);
        assert_eq!(watch.due(&at(90), &settings).unwrap().1, Due::Breaks);
    }
}
