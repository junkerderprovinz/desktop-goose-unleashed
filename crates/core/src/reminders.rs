//! Keeps an eye on the time and speaks up when something is due.

use std::collections::HashMap;

use serde_json::Value;

use crate::figure::Act;
use crate::ideas::Muse;
use crate::mind::{Perch, held};
use crate::news::Item;
use crate::script::next_frame;
use crate::settings::{Helper, Settings, minutes_of};
use crate::shell::{Effect, Event, Moment};
use crate::world::{Play, World};
use crate::{pranks::loot, pranks::scraps};

const MINUTE: f64 = 60_000.;
const DAY: f64 = 24. * 60. * MINUTE;
const LOOK: f64 = 15_000.;
const REFRESH: f64 = 10. * MINUTE;
/// After a calendar was out of reach. Every further failure doubles it.
const RETRY: f64 = MINUTE;
/// After so many failures she makes do with what the other calendars know.
const PATIENCE: i32 = 4;
/// What was read longer ago says nothing about today, because the computer may have been asleep.
const FRESH: f64 = 2. * REFRESH;
/// So long after its start an appointment is still worth a word, because the computer may have been asleep.
const GRACE: f64 = 5. * MINUTE;
const NAG: f64 = 5. * MINUTE;
/// So long without a key or the pointer counts as having been up.
const REST: f64 = 5. * MINUTE;
/// The same where only the pointer can be seen, which whoever types leaves alone for a while as well.
const REST_UNHEARD: f64 = 15. * MINUTE;
const WATER: f64 = 60. * MINUTE;
const SITTING: f64 = 90. * MINUTE;
const TOLD: &str = "goose-told";
const NEWER: &str = "goose-newer";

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
    /// When the last answer of the calendars came in, and the last one with nothing missing.
    heard: f64,
    complete: f64,
    failures: i32,
    /// The appointments she had no chance to mention yet.
    owed: Vec<String>,
    /// What she has said, and when.
    told: HashMap<String, f64>,
    /// The latest version she was told about.
    newer: Option<String>,
}

impl Watch {
    pub fn new(now: f64, pointer: kurbo::Point, memory: &HashMap<String, String>) -> Self {
        let mut watch = Self { since: now, sitting: now, moved: now, pointer, ..Self::default() };
        watch.recall(memory);
        watch
    }

    fn recall(&mut self, memory: &HashMap<String, String>) {
        self.told = memory.get(TOLD).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    }

    /// Whether an appointment is worth a word. One she had to keep to herself is until it is over.
    fn is_near(&self, e: &Event, now: f64, lead: f64) -> bool {
        let owed = self.owed.contains(&e.id) && now < e.end;
        !e.all_day && now >= e.start - lead * MINUTE && (now < e.start + GRACE || owed)
    }

    /// The clock was set back to `now`, and whatever counts from a later time would have to wait for that.
    fn set_back(&mut self, now: f64) {
        (self.looked, self.read) = (0., 0.);
        let times = [&mut self.since, &mut self.sitting, &mut self.moved, &mut self.heard, &mut self.complete];
        times.into_iter().chain(self.told.values_mut()).for_each(|at| *at = at.min(now));
    }

    /// The first thing worth a word right now, with the key it goes by in `told`.
    fn due(&self, m: &Moment, settings: &Settings) -> Option<(String, Due)> {
        let now = m.unix;
        let told = |key: &str| self.told.get(key).copied();
        let event = self.events.iter().find_map(|e| {
            let key = format!("event {}", e.id);
            (self.is_near(e, now, settings.lead) && told(&key).is_none())
                .then(|| (key, Due::Event { title: e.title.clone(), start: e.start }))
        });
        // Whoever starts the computer in the afternoon needs no plan for the morning.
        let daily = |on: bool, name: &str, time: &str, hours: u32, due: Due| {
            let start = minutes_of(time)?;
            let key = format!("{name} {time} {}", m.midnight);
            let on = on && told(&key).is_none() && m.minute >= start && m.minute < start + hours * 60;
            on.then_some((key, due))
        };
        let lately = |key: &str, from: f64, span: f64| now - told(key).unwrap_or(0.).max(from) < span;
        let some = self.failures >= PATIENCE && !self.events.is_empty() && now - self.heard < FRESH;
        let read = settings.calendars.is_empty() || now - self.complete < FRESH || some;
        let sits = now - self.moved < rest(m) && !lately("breaks", self.sitting, SITTING);
        event
            .or_else(|| daily(settings.digest && read, "digest", &settings.digest_at, 4, Due::Digest))
            .or_else(|| daily(settings.home, "home", &settings.home_at, 2, Due::Home))
            .or_else(|| (settings.breaks && sits).then(|| ("breaks".into(), Due::Breaks)))
            .or_else(|| (settings.water && !lately("water", self.since, WATER)).then(|| ("water".into(), Due::Water)))
    }
}

impl World {
    /// Takes over from another page, which has said and counted things in the meantime.
    pub(crate) fn recall(&mut self, memory: &HashMap<String, String>) {
        self.watch.recall(memory);
        self.news.recall(memory);
        self.ideas = Muse::new(memory);
        self.habits.recall(memory);
        self.perch = Perch::recall(memory);
        self.shuffle_papers();
    }

    /// Appointments came in.
    pub(crate) fn agenda(&mut self, events: Vec<Event>, unread: &[Value]) {
        let Moment { unix: now, midnight, .. } = self.moment;
        let watch = &mut self.watch;
        // A calendar out of reach for a moment must not make her forget the day.
        watch.events.retain(|old| unread.contains(&old.calendar) && old.end > midnight && events.iter().all(|new| new.id != old.id));
        watch.events.extend(events);
        watch.heard = now;
        if unread.is_empty() {
            (watch.complete, watch.failures) = (now, 0);
        } else {
            let wait = (RETRY * 2f64.powi(watch.failures)).min(REFRESH);
            watch.read = now + wait - REFRESH;
            watch.failures = (watch.failures + 1).min(PATIENCE);
        }
    }

    pub(crate) fn read_calendars(&mut self) {
        let now = self.moment.unix;
        let changed = self.watch.calendars != self.settings.calendars;
        if !changed && now - self.watch.read < REFRESH {
            return;
        }
        self.watch.read = now;
        if changed {
            self.watch.calendars.clone_from(&self.settings.calendars);
            self.watch.events.clear();
            (self.watch.complete, self.watch.failures) = (0., 0);
        }
        if !self.settings.calendars.is_empty() {
            let from = self.moment.midnight;
            self.effects.push(Effect::Agenda { from, to: from + 2. * DAY });
        }
    }

    fn today(&self) -> impl Iterator<Item = &Event> {
        let from = self.moment.midnight;
        // Not every day has 24 hours, so the end counts from the minute the clock shows.
        let Moment { unix, minute, .. } = self.moment;
        let to = unix - unix.rem_euclid(MINUTE) + (24. * 60. - f64::from(minute)) * MINUTE;
        self.watch.events.iter().filter(move |e| e.start < to && e.end > from)
    }

    /// Whether a question has to wait. An appointment waits for fewer things than the rest.
    pub(crate) fn engaged(&self, urgent: bool) -> bool {
        let asks = self.bubble.as_ref().is_some_and(|b| if urgent { b.urgent } else { b.asks() });
        let open = self.open && !(urgent && self.answered_all());
        let taken = asks || self.errand.as_ref().is_some_and(|e| e.held.is_some() || (e.waiting && !urgent));
        self.who.is_none() || open || self.aside || self.drag.is_some() || taken
    }

    pub(crate) fn tell_time(&mut self, moment: Moment) {
        if moment.unix < self.moment.unix {
            self.watch.set_back(moment.unix);
            self.news.set_back(moment.unix);
        }
        self.moment = moment;
    }

    /// Keeps in mind that something was said.
    fn told(&mut self, key: String) {
        let now = self.moment.unix;
        self.watch.told.insert(key, now);
        self.watch.told.retain(|_, at| now - *at < 2. * DAY);
        let value = serde_json::to_string(&self.watch.told).unwrap();
        self.effects.push(Effect::Keep { key: TOLD, value });
    }
}

fn rest(m: &Moment) -> f64 {
    if m.idle.is_some() { REST } else { REST_UNHEARD }
}

/// What the clock shows when an event starts, in minutes after midnight.
fn minute_of(start: f64, now: &Moment) -> u32 {
    let away = ((start - now.unix + now.unix.rem_euclid(MINUTE)) / MINUTE).floor();
    (f64::from(now.minute) + away).rem_euclid(24. * 60.) as u32
}

/// Looks at the clock and says what is due, unless this is a bad moment. Then it stays due.
pub(crate) fn look(play: &Play) {
    let due = play.with(|w| {
        w.read_calendars();
        w.read_feeds();
        w.ask_for_ideas();
        let now = w.moment.unix;
        let watch = &mut w.watch;
        let active = match w.moment.idle {
            Some(idle) => now - idle,
            // In a page and under Wayland the pointer seems to lie still while somebody works in another window.
            None if w.pointer != watch.pointer || !w.real_pointer => now,
            None => watch.moved,
        };
        if active - watch.moved > rest(&w.moment) {
            watch.sitting = active;
        }
        (watch.pointer, watch.moved) = (w.pointer, watch.moved.max(active));
        if now - watch.looked < LOOK {
            return None;
        }
        watch.looked = now;
        if w.engaged(true) {
            let near = |e: &&Event| w.watch.is_near(e, now, w.settings.lead);
            w.watch.owed = w.watch.events.iter().filter(near).map(|e| e.id.clone()).collect();
            return None;
        }
        let due = w.watch.due(&w.moment, &w.settings);
        if !matches!(due, Some((_, Due::Event { .. }))) && w.engaged(false) {
            return None;
        }
        let Some((key, due)) = due else {
            return w.news.next(now).map(|item| (String::new(), Due::News(item)));
        };
        // Paper and water take an errand of their own, so they wait for the end of another one.
        let walks = due == Due::Digest || (due == Due::Water && w.who == Some(Helper::Raccoon));
        if walks && w.errand.is_some() {
            return None;
        }
        if due != Due::Digest {
            w.told(key.clone());
        }
        Some((key, due))
    });
    let Some((key, due)) = due else { return };
    match due {
        Due::Event { title, start } => remind(play, title, start),
        Due::Digest => bring_plan(play, key),
        Due::Home => send_home(play),
        Due::Breaks => play.say("breakLines", 5000.),
        Due::Water if play.with(|w| w.who == Some(Helper::Raccoon)) => loot::offer_water(play),
        Due::Water => play.say("waterLines", 5000.),
        Due::News(item) => bring_news(play, item),
    }
}

/// She walks to the middle of the screen, or in quiet mode to her corner, and stays until somebody answers.
/// Every answer comes with what she says to it, and `then` hears which one it was. A question that is gone
/// before somebody answered counts as put off, which is the second one.
pub(crate) fn insist(play: &Play, text: String, answers: [(String, String); 2], then: impl FnOnce(&Play, usize) + 'static) {
    play.drop_everything();
    let question = play.with(|w| {
        let labels = answers.each_ref().map(|(label, _)| label.clone());
        w.ask(text, &labels)
    });
    play.perform(|play| async move {
        let place = play.with(|w| {
            w.errand.as_mut().unwrap().waiting = true;
            if w.quiet() {
                return w.home();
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
            if me.with(|w| w.bubble.as_ref().is_none_or(|b| b.question != question)) {
                return then(&me, 1);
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
            w.g.target = w.quiet().then(|| w.home());
        });
        then(&me, picked);
    });
}

fn send_home(play: &Play) {
    if play.with(|w| w.engaged(false)) {
        return after(play, MINUTE, send_home);
    }
    let (line, going, later, nag) = play.with(|w| (w.deal_text("homeLines"), w.text("going"), w.text("later"), w.text("nag")));
    play.sound("horn");
    insist(play, line, [(going, String::new()), (later, nag)], |play, picked| {
        if picked == 1 {
            after(play, NAG, |play| {
                if play.with(|w| w.settings.home) {
                    send_home(play);
                }
            });
        }
    });
}

fn after(play: &Play, ms: f64, then: impl FnOnce(&Play) + 'static) {
    let me = play.clone();
    let (until, by_the_clock) = play.with(|w| (w.now + ms, w.moment.unix + ms));
    play.aside(async move {
        // In a hidden page only the clock goes on, and the clock may be set back.
        while me.with(|w| w.now < until && w.moment.unix < by_the_clock) {
            next_frame().await;
        }
        then(&me);
    });
}

pub(crate) fn remind(play: &Play, title: String, start: f64) {
    if play.with(|w| w.engaged(true)) {
        return after(play, MINUTE, move |play| remind(play, title, start));
    }
    if play.with(|w| w.open) {
        play.close_panel();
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
            after(play, NAG, move |play| {
                if play.with(|w| w.settings.stubborn) {
                    remind(play, title, start);
                }
            });
        }
    });
    play.with(|w| w.bubble.as_mut().unwrap().urgent = true);
}

fn bring_plan(play: &Play, key: String) {
    play.drop_everything();
    let lines = play.with(|w| {
        let line = |e: &Event| {
            let minute = minute_of(e.start, &w.moment);
            let time = if e.all_day { String::new() } else { format!("{:02}:{:02}", minute / 60, minute % 60) };
            let title = if e.title.is_empty() { w.text("untitled") } else { e.title.clone() };
            (time, title)
        };
        w.today().map(line).collect::<Vec<_>>()
    });
    scraps::fetch(play, true, move |w| {
        w.told(key);
        scraps::plan(w, lines)
    });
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
        play.with(|w| {
            if picked == 1 {
                return w.news.later(item, w.moment.unix);
            }
            w.settle_news(item);
            w.effects.extend(link.map(Effect::OpenLink));
        });
    });
}

/// A new version is out that only the user can install.
pub(crate) fn point_to(play: &Play, version: String, page: String) {
    // The shell mentions it at every look for updates.
    let known = play.with(|w| w.watch.newer.replace(version.clone()));
    if known.as_ref() != Some(&version) {
        offer(play, version, page);
    }
}

fn offer(play: &Play, version: String, page: String) {
    if play.with(|w| w.watch.newer.as_ref() != Some(&version)) {
        return;
    }
    if play.with(|w| w.engaged(false) || w.busy()) {
        return after(play, MINUTE, move |play| offer(play, version, page));
    }
    let (text, open, later) = play.with(|w| (w.text("newer").replace("{version}", &version), w.text("open"), w.text("later")));
    play.with(|w| w.effects.push(Effect::Keep { key: NEWER, value: version }));
    play.sound("horn");
    insist(play, text, [(open, String::new()), (later, String::new())], |play, picked| {
        if picked == 0 {
            play.with(|w| w.effects.push(Effect::OpenLink(page)));
        }
    });
}

/// A new version lies in place and only waits for a restart.
pub(crate) fn molt(play: &Play) {
    if play.with(|w| w.engaged(false) || w.busy()) {
        return after(play, MINUTE, molt);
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
    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{click, goose, middle, settings, until};
    use crate::shell::{Feed, Input, Letter, Notice, PanelAct};

    fn at(minute: u32) -> Moment {
        Moment { unix: 1e12 + f64::from(minute) * MINUTE, midnight: 1e12, minute, ..Moment::default() }
    }

    #[test]
    fn a_version_she_cannot_fetch_herself_is_offered_with_its_page() {
        let mut goose = goose(json!({}));
        goose.input(Input::Newer { version: "9.1.0".into(), page: "https://example.com/v9.1.0".into() });
        let text = goose.play.with(|w| w.bubble.as_ref().unwrap().text.text.clone());
        assert!(text.contains("9.1.0"), "{text}");
        goose.play.with(|w| w.answered = Some(0));
        assert!(until(&mut goose, |_, effects| effects.contains(&Effect::OpenLink("https://example.com/v9.1.0".into()))));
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
    fn an_event_that_has_just_started_is_still_due() {
        let mut watch = watch();
        watch.events = vec![Event { id: "dentist".into(), start: at(600).unix, ..Event::default() }];
        let due = |minute| watch.due(&at(minute), &Settings::default()).is_some();
        assert_eq!((due(599), due(604), due(605)), (true, true, false));
    }

    #[test]
    fn nobody_gets_the_plan_for_the_morning_in_the_afternoon() {
        let settings = Settings { digest: true, ..Settings::default() };
        let due = |minute| watch().due(&at(minute), &settings).map(|(_, due)| due);
        assert_eq!((due(479), due(480), due(720)), (None, Some(Due::Digest), None));
    }

    #[test]
    fn times_are_right_on_a_day_with_23_hours() {
        let midnight = 1.7740008e12;
        // The clock went from 2 to 3, so it shows 9 after 8 hours.
        let now = Moment { unix: midnight + 480.5 * MINUTE, midnight, minute: 540, ..Moment::default() };
        assert_eq!(minute_of(midnight + 540. * MINUTE, &now), 600);
        assert_eq!(minute_of(midnight + 480. * MINUTE, &now), 540);
    }

    #[test]
    fn a_new_time_counts_on_the_same_day() {
        let mut settings = Settings { digest: true, ..Settings::default() };
        let mut watch = watch();
        let (key, _) = watch.due(&at(480), &settings).unwrap();
        watch.told.insert(key, 0.);
        assert_eq!(watch.due(&at(540), &settings), None);
        settings.digest_at = "09:00".into();
        assert_eq!(watch.due(&at(540), &settings).unwrap().1, Due::Digest);
    }

    #[test]
    fn nobody_is_told_to_get_up_who_is_not_there() {
        let settings = Settings { breaks: true, ..Settings::default() };
        let mut watch = watch();
        watch.moved = at(120).unix - REST_UNHEARD;
        assert_eq!(watch.due(&at(120), &settings), None);
        watch.moved = at(119).unix;
        assert_eq!(watch.due(&at(120), &settings).unwrap().1, Due::Breaks);
    }

    #[test]
    fn water_and_breaks_come_back_after_their_time() {
        let settings = Settings { water: true, breaks: true, ..Settings::default() };
        let mut watch = watch();
        watch.moved = at(89).unix;
        assert_eq!(watch.due(&at(59), &settings), None);
        assert_eq!(watch.due(&at(60), &settings).unwrap().1, Due::Water);
        watch.told.insert("water".into(), at(60).unix);
        assert_eq!(watch.due(&at(89), &settings), None);
        assert_eq!(watch.due(&at(90), &settings).unwrap().1, Due::Breaks);
    }

    fn noon(minutes: f64) -> Moment {
        let unix = 1e12 + minutes * MINUTE;
        Moment { unix, midnight: 1e12 - 720. * MINUTE, minute: 720 + minutes as u32, weekday: 3, month: 3, day: 14, idle: None }
    }

    fn event(id: &str, minutes: f64) -> Event {
        let start = noon(minutes).unix;
        Event { id: format!("{id}/{start}"), title: id.into(), start, end: start + 30. * MINUTE, ..Event::default() }
    }

    fn clock(goose: &mut Goose, minutes: f64) -> Vec<Effect> {
        goose.input(Input::Clock(noon(minutes)));
        goose.step(16.)
    }

    fn plan(goose: &mut Goose, events: Vec<Event>) {
        goose.input(Input::Agenda { events, unread: vec![] });
    }

    /// The question that waits for an answer.
    fn asked(goose: &Goose) -> String {
        goose.play.with(|w| if w.answers().next().is_some() { w.bubble.as_ref().unwrap().text.text.clone() } else { String::new() })
    }

    fn reply(goose: &mut Goose, i: usize) {
        let at = goose.play.with(|w| w.answers().nth(i)).unwrap().center();
        click(goose, at);
        goose.step(16.);
    }

    fn asks_again(goose: &mut Goose) -> bool {
        (0..3).any(|_| until(goose, |goose, _| !asked(goose).is_empty()))
    }

    fn news(goose: &mut Goose, notice: Notice) {
        let feed = |notices| Input::Feeds(vec![Feed { id: 4.into(), source: "Pond".into(), notices, again: 0. }]);
        goose.input(feed(vec![]));
        goose.input(feed(vec![notice]));
    }

    fn reader() -> Goose {
        goose(json!({ "mode": "quiet", "feeds": [{ "id": 4, "client": "feed" }], "calendars": [{ "id": 1 }] }))
    }

    #[test]
    fn the_plan_of_the_day_waits_for_the_calendars() {
        let mut goose = goose(json!({ "mode": "quiet", "digest": true, "digestAt": "12:00", "calendars": [{ "id": 1 }] }));
        let brings = |goose: &Goose| goose.play.with(|w| w.errand.is_some());
        clock(&mut goose, 1.);
        assert!(!brings(&goose));
        plan(&mut goose, vec![event("Dentist", 60.)]);
        clock(&mut goose, 2.);
        assert!(brings(&goose));
    }

    #[test]
    fn the_plan_ends_with_the_day_whatever_the_seconds_say() {
        let mut goose = reader();
        let whole = |days: f64| {
            let start = noon(720.).unix + days * DAY;
            Event { id: days.to_string(), start, end: start + DAY, all_day: true, ..Event::default() }
        };
        plan(&mut goose, vec![whole(-1.), whole(0.)]);
        goose.input(Input::Clock(Moment { unix: noon(0.).unix + 7_300., ..noon(0.) }));
        assert_eq!(goose.play.with(|w| w.today().map(|e| e.id.clone()).collect::<Vec<_>>()), ["-1"]);
    }

    fn planner() -> Goose {
        goose(json!({ "mode": "quiet", "digest": true, "digestAt": "12:00", "calendars": [{ "id": 1 }, { "id": 2 }] }))
    }

    fn brings(goose: &Goose) -> bool {
        goose.play.with(|w| w.errand.is_some())
    }

    /// Noon some days later, and some minutes.
    fn days_later(goose: &mut Goose, days: f64, minutes: f64) {
        let now = noon(minutes);
        goose.input(Input::Clock(Moment { unix: now.unix + days * DAY, midnight: now.midnight + days * DAY, ..now }));
        goose.step(16.);
    }

    #[test]
    fn after_a_sleep_the_plan_waits_for_the_calendars_of_today() {
        let mut goose = planner();
        plan(&mut goose, vec![event("Dentist", 60.)]);
        days_later(&mut goose, 3., 1.);
        assert!(!brings(&goose));
        plan(&mut goose, vec![]);
        days_later(&mut goose, 3., 2.);
        assert!(brings(&goose));
    }

    #[test]
    fn with_a_calendar_out_of_reach_the_plan_comes_a_little_later() {
        let mut goose = planner();
        let answer = |goose: &mut Goose| goose.input(Input::Agenda { events: vec![from(2, "Dentist", 60.)], unread: vec![1.into()] });
        answer(&mut goose);
        let came = (0..30).find(|minute| {
            if clock(&mut goose, f64::from(*minute)).iter().any(|e| matches!(e, Effect::Agenda { .. })) {
                answer(&mut goose);
            }
            brings(&goose)
        });
        assert!((5..15).contains(&came.unwrap()), "{came:?}");
    }

    #[test]
    fn a_plan_she_was_kept_from_bringing_comes_after_all() {
        let mut goose = planner();
        plan(&mut goose, vec![]);
        clock(&mut goose, 0.);
        assert!(brings(&goose));
        clock(&mut goose, 1.);
        goose.input(Input::Menu(crate::shell::MenuAct::Ask));
        goose.input(Input::Panel(PanelAct::Close));
        assert!(!brings(&goose));
        clock(&mut goose, 2.);
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.stage.count(crate::stage::Kind::Scrap) == 1)));
        assert!(until(&mut goose, |goose, _| !brings(goose)));
        clock(&mut goose, 3.);
        assert!(!brings(&goose), "one plan a day");
    }

    fn from(calendar: u32, id: &str, minutes: f64) -> Event {
        Event { calendar: calendar.into(), ..event(id, minutes) }
    }

    #[test]
    fn a_calendar_out_of_reach_keeps_only_its_own_appointments() {
        let mut goose = planner();
        plan(&mut goose, vec![from(1, "Dentist", 60.), from(2, "Hairdresser", 60.)]);
        goose.input(Input::Agenda { events: vec![from(1, "Dentist", 300.)], unread: vec![2.into()] });
        let mut left = goose.play.with(|w| w.today().map(|e| (e.title.clone(), e.start)).collect::<Vec<_>>());
        left.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(left, [("Dentist".into(), noon(300.).unix), ("Hairdresser".into(), noon(60.).unix)]);
    }

    /// A task on its way in the open panel.
    fn at_work() -> Goose {
        let mut goose = goose(json!({ "mode": "quiet", "calendars": [{ "id": 1 }] }));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(crate::shell::MenuAct::Ask));
        goose.input(Input::Panel(PanelAct::Send { text: "Tidy up".into(), pictures: vec![], files: vec![] }));
        goose
    }

    #[test]
    fn a_finished_answer_makes_way_for_an_appointment() {
        let mut goose = at_work();
        goose.input(Input::Brain(1, crate::shell::Brain::Done(json!({ "text": "Tidy." }))));
        plan(&mut goose, vec![event("Dentist", 5.)]);
        clock(&mut goose, 0.);
        assert!(asked(&goose).contains("Dentist"));
    }

    #[test]
    fn an_appointment_she_had_to_keep_to_herself_comes_as_long_as_it_lasts() {
        for (free, late) in [(20., true), (40., false)] {
            let mut goose = at_work();
            plan(&mut goose, vec![event("Dentist", 5.)]);
            for minute in 0..15 {
                clock(&mut goose, f64::from(minute));
            }
            goose.input(Input::Panel(PanelAct::Close));
            clock(&mut goose, free);
            assert_eq!(asked(&goose).contains("Dentist"), late, "{free}");
        }
    }

    #[test]
    fn whoever_cannot_be_seen_is_told_to_get_up_all_the_same() {
        let tells = |real_pointer: bool| {
            let mut goose = goose(json!({ "breaks": true, "mode": "quiet" }));
            goose.play.with(|w| w.real_pointer = real_pointer);
            (0..=90).for_each(|minute| drop(clock(&mut goose, f64::from(minute))));
            goose.play.with(|w| w.watch.told.contains_key("breaks"))
        };
        assert_eq!((tells(false), tells(true)), (true, false));
    }

    #[test]
    fn whoever_only_types_for_a_while_has_not_been_up() {
        let mut goose = goose(json!({ "breaks": true, "mode": "quiet" }));
        for minute in 0..=90 {
            if minute % 10 == 0 {
                goose.input(Input::Pointer(kurbo::Point::new(f64::from(minute), 5.), crate::shell::Look::Arrow));
            }
            clock(&mut goose, f64::from(minute));
        }
        assert!(goose.play.with(|w| w.watch.told.contains_key("breaks")));
    }

    /// Whether she asks for a break after 90 minutes, in which the keyboard was left alone for as long as `idle` says.
    fn asks_for_a_break(idle: impl Fn(i32) -> i32) -> bool {
        let mut goose = goose(json!({ "breaks": true, "mode": "quiet" }));
        for minute in 0..=90 {
            goose.input(Input::Clock(Moment { idle: Some(f64::from(idle(minute)) * MINUTE), ..noon(minute.into()) }));
            goose.step(16.);
        }
        goose.play.with(|w| w.watch.told.contains_key("breaks"))
    }

    #[test]
    fn where_the_system_counts_the_keys_whoever_types_is_there() {
        assert!(asks_for_a_break(|_| 0));
    }

    #[test]
    fn a_few_minutes_without_a_key_count_as_a_rest() {
        assert!(!asks_for_a_break(|minute| if (40..=47).contains(&minute) { minute - 40 } else { 0 }));
        assert!(asks_for_a_break(|minute| if (40..=43).contains(&minute) { minute - 40 } else { 0 }));
    }

    #[test]
    fn the_raccoon_offers_his_water_once_his_paws_are_free() {
        let mut goose = goose(json!({ "helper": "raccoon", "mode": "quiet", "water": true }));
        goose.input(Input::Poke("prank:foam".into()));
        assert!(brings(&goose));
        clock(&mut goose, 60.);
        assert!(goose.play.with(|w| w.watch.told.is_empty()));
        assert!(until(&mut goose, |goose, _| !brings(goose)));
        clock(&mut goose, 61.);
        assert!(brings(&goose));
    }

    /// The clock moves on, but the page is hidden and she stands still.
    fn unseen(goose: &mut Goose, minutes: f64) -> Vec<Effect> {
        goose.input(Input::Clock(noon(minutes)));
        goose.step(0.)
    }

    #[test]
    fn an_answer_belongs_to_the_question_on_the_screen() {
        let mut goose = reader();
        let link = Some("https://example.com/bread".into());
        news(&mut goose, Notice { id: "7".into(), title: "Bread".into(), link, ..Notice::default() });
        unseen(&mut goose, 0.);
        assert!(asked(&goose).contains("Bread"));
        plan(&mut goose, vec![event("Dentist", 5.)]);
        unseen(&mut goose, 1.);
        assert!(asked(&goose).contains("Dentist"));
        goose.play.with(|w| w.answered = Some(0));
        let effects = goose.step(16.);
        assert!(!effects.iter().any(|e| matches!(e, Effect::OpenLink(_))));
        assert!(asked(&goose).is_empty());
    }

    #[test]
    fn what_was_put_off_comes_back_on_time_in_a_hidden_page() {
        let mut goose = reader();
        plan(&mut goose, vec![event("Dentist", 5.)]);
        clock(&mut goose, 0.);
        reply(&mut goose, 1);
        unseen(&mut goose, 4.);
        assert!(asked(&goose).is_empty());
        unseen(&mut goose, 6.);
        assert!(asked(&goose).contains("Dentist"));
    }

    #[test]
    fn a_clock_set_back_keeps_nothing_waiting() {
        let mut goose = goose(json!({
            "mode": "quiet", "water": true, "feeds": [{ "id": 4, "client": "feed" }], "calendars": [{ "id": 1 }]
        }));
        clock(&mut goose, 120.);
        assert!(goose.play.with(|w| w.watch.told.contains_key("water")));
        let effects = clock(&mut goose, 0.);
        assert!(effects.iter().any(|e| matches!(e, Effect::Agenda { .. })) && effects.iter().any(|e| matches!(e, Effect::Feeds(_))));
        plan(&mut goose, vec![event("Dentist", 6.)]);
        clock(&mut goose, 1.);
        assert!(asked(&goose).contains("Dentist"));
        reply(&mut goose, 0);
        clock(&mut goose, 61.);
        assert!(goose.play.with(|w| w.watch.told["water"] == noon(61.).unix));
    }

    #[test]
    fn a_new_version_counts_as_told_once_she_asks_about_it() {
        let mut goose = goose(json!({ "mode": "quiet" }));
        let newer = || Input::Newer { version: "9.1.0".into(), page: "https://example.com/v9.1.0".into() };
        let told = |effects: &[Effect]| effects.iter().filter(|e| matches!(e, Effect::Keep { key: "goose-newer", .. })).count();
        goose.input(Input::Menu(crate::shell::MenuAct::Ask));
        goose.input(newer());
        goose.input(newer());
        assert_eq!(told(&goose.step(16.)), 0);
        goose.input(Input::Panel(PanelAct::Close));
        let mut count = 0;
        until(&mut goose, |_, effects| {
            count += told(effects);
            false
        });
        assert!(asked(&goose).contains("9.1.0"));
        assert_eq!(count, 1);
    }

    #[test]
    fn a_page_that_takes_over_repeats_nothing() {
        let mut goose = reader();
        let dentist = event("Dentist", 5.);
        let told = json!({ format!("event {}", dentist.id): noon(1.).unix }).to_string();
        plan(&mut goose, vec![dentist, event("Hairdresser", 6.)]);
        goose.input(Input::Time(noon(1.)));
        assert_eq!(asked(&goose), "");
        goose.input(Input::Memory([(TOLD.into(), told)].into()));
        clock(&mut goose, 2.);
        assert!(asked(&goose).contains("Hairdresser"));
    }

    #[test]
    fn an_appointment_does_not_wait_behind_the_news() {
        let mut goose = reader();
        news(&mut goose, Notice { id: "7".into(), title: "Bread".into(), ..Notice::default() });
        clock(&mut goose, 0.);
        assert!(asked(&goose).contains("Bread"));
        plan(&mut goose, vec![event("Dentist", 5.)]);
        clock(&mut goose, 1.);
        assert!(asked(&goose).contains("Dentist"));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.)).is_some());
    }

    #[test]
    fn an_appointment_only_waits_behind_a_letter_somebody_answers() {
        let mut goose = reader();
        let letter = Some(Letter { text: "Yes.".into(), reply: "https://example.com/reply/7".into() });
        news(&mut goose, Notice { id: "7".into(), title: "An answer".into(), letter, ..Notice::default() });
        clock(&mut goose, 0.);
        goose.input(Input::Panel(PanelAct::Writes { on: true }));
        plan(&mut goose, vec![event("Dentist", 5.)]);
        clock(&mut goose, 1.);
        assert!(goose.panel().is_some());
        goose.input(Input::Panel(PanelAct::Writes { on: false }));
        clock(&mut goose, 2.);
        assert!(asked(&goose).contains("Dentist"));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.)).is_some());
    }

    #[test]
    fn one_appointment_waits_for_the_answer_to_another() {
        let mut goose = reader();
        plan(&mut goose, vec![event("Dentist", 5.), event("Hairdresser", 5.)]);
        clock(&mut goose, 0.);
        clock(&mut goose, 1.);
        assert!(asked(&goose).contains("Dentist"));
        reply(&mut goose, 0);
        clock(&mut goose, 2.);
        assert!(asked(&goose).contains("Hairdresser"));
    }

    #[test]
    fn a_question_that_was_clicked_away_comes_back() {
        let mut goose = reader();
        goose.input(Input::Poke("remind".into()));
        assert!(!asked(&goose).is_empty());
        for _ in 0..2 {
            let at = middle(&goose);
            click(&mut goose, at);
            goose.step(16.);
        }
        assert!(asked(&goose).is_empty() && goose.panel().is_none());
        assert!(asks_again(&mut goose));
    }

    #[test]
    fn nothing_comes_back_once_that_is_switched_off() {
        let mut goose = reader();
        goose.input(Input::Poke("remind".into()));
        reply(&mut goose, 1);
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "quiet", "stubborn": false })))));
        assert!(!asks_again(&mut goose));
    }

    #[test]
    fn whoever_stays_a_little_longer_is_asked_again() {
        let mut goose = goose(json!({ "mode": "quiet", "home": true, "homeAt": "12:00" }));
        clock(&mut goose, 1.);
        assert!(!asked(&goose).is_empty());
        reply(&mut goose, 1);
        assert!(asked(&goose).is_empty());
        assert!(asks_again(&mut goose));
        reply(&mut goose, 0);
        assert!(!asks_again(&mut goose));
    }

    #[test]
    fn the_events_of_a_calendar_go_with_it() {
        let calendars = |ids: &[u32]| json!({ "mode": "quiet", "calendars": ids.iter().map(|id| json!({ "id": id })).collect::<Vec<_>>() });
        let mut goose = goose(calendars(&[1, 2]));
        plan(&mut goose, vec![event("Dentist", 5.)]);
        goose.input(Input::Settings(Box::new(settings(calendars(&[2])))));
        goose.input(Input::Agenda { events: vec![], unread: vec![1.into()] });
        clock(&mut goose, 1.);
        assert_eq!(asked(&goose), "");
    }

    #[test]
    fn a_calendar_out_of_reach_is_tried_again_soon_and_then_less_often() {
        let mut goose = reader();
        goose.step(16.);
        let asks = |effects: Vec<Effect>| effects.iter().any(|e| matches!(e, Effect::Agenda { .. }));
        let mut tries = vec![];
        goose.input(Input::Agenda { events: vec![], unread: vec![1.into()] });
        for minute in 0..30 {
            if asks(clock(&mut goose, f64::from(minute))) {
                tries.push(minute);
                goose.input(Input::Agenda { events: vec![], unread: vec![1.into()] });
            }
        }
        assert_eq!(tries, [1, 3, 7, 15, 25]);
        plan(&mut goose, vec![]);
        assert!(!asks(clock(&mut goose, 31.)) && asks(clock(&mut goose, 35.)));
    }
}
