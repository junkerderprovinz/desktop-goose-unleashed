//! Keeps an eye on the time and speaks up when something is due.

use std::collections::HashMap;

use serde_json::Value;

use crate::figure::Act;
use crate::ideas::Muse;
use crate::mind::held;
use crate::news::Item;
use crate::script::next_frame;
use crate::settings::{Helper, Settings, minutes_of};
use crate::shell::{Effect, Event, Moment};
use crate::world::{Play, World};
use crate::{bubble::Bubble, pranks::loot, pranks::scraps};

const MINUTE: f64 = 60_000.;
const DAY: f64 = 24. * 60. * MINUTE;
const LOOK: f64 = 15_000.;
const REFRESH: f64 = 10. * MINUTE;
/// After a calendar was out of reach. Every further failure doubles it.
const RETRY: f64 = MINUTE;
/// So long after its start an appointment is still worth a word, because the computer may have been asleep.
const GRACE: f64 = 5. * MINUTE;
const NAG: f64 = 5. * MINUTE;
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
    /// Every calendar has answered.
    complete: bool,
    failures: i32,
    /// What she has said, and when.
    told: HashMap<String, f64>,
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

    /// The first thing worth a word right now, with the key it goes by in `told`.
    fn due(&self, m: &Moment, settings: &Settings) -> Option<(String, Due)> {
        let now = m.unix;
        let told = |key: &str| self.told.get(key).copied();
        let event = self.events.iter().find_map(|e| {
            let key = format!("event {}", e.id);
            let soon = !e.all_day && now < e.start + GRACE && now >= e.start - settings.lead * MINUTE;
            (soon && told(&key).is_none()).then(|| (key, Due::Event { title: e.title.clone(), start: e.start }))
        });
        // Whoever starts the computer in the afternoon needs no plan for the morning.
        let daily = |on: bool, name: &str, time: &str, hours: u32, due: Due| {
            let start = minutes_of(time)?;
            let key = format!("{name} {time} {}", m.midnight);
            let on = on && told(&key).is_none() && m.minute >= start && m.minute < start + hours * 60;
            on.then_some((key, due))
        };
        let lately = |key: &str, from: f64, span: f64| now - told(key).unwrap_or(0.).max(from) < span;
        // With one calendar out of reach for good she brings what the others know.
        let read = settings.calendars.is_empty() || self.complete || (!self.events.is_empty() && now - self.since > REFRESH);
        let sits = now - self.moved < REST && !lately("breaks", self.sitting, SITTING);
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
        self.shuffle_papers();
    }

    /// Appointments came in.
    pub(crate) fn agenda(&mut self, events: Vec<Event>, complete: bool) {
        // A calendar out of reach for a moment must not make her forget the day.
        let known = if complete { vec![] } else { std::mem::take(&mut self.watch.events) };
        let kept = known.into_iter().filter(|old| events.iter().all(|new| new.id != old.id)).collect::<Vec<_>>();
        let watch = &mut self.watch;
        watch.events = kept.into_iter().chain(events).collect();
        watch.complete |= complete;
        if complete {
            watch.failures = 0;
        } else {
            let wait = (RETRY * 2f64.powi(watch.failures)).min(REFRESH);
            watch.read = self.moment.unix + wait - REFRESH;
            watch.failures = (watch.failures + 1).min(4);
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
            (self.watch.complete, self.watch.failures) = (false, 0);
        }
        if !self.settings.calendars.is_empty() {
            let from = self.moment.midnight;
            self.effects.push(Effect::Agenda { from, to: from + 2. * DAY });
        }
    }

    fn today(&self) -> impl Iterator<Item = &Event> {
        let from = self.moment.midnight;
        // Not every day has 24 hours.
        let to = self.moment.unix + (24. * 60. - f64::from(self.moment.minute)) * MINUTE;
        self.watch.events.iter().filter(move |e| e.start < to && e.end > from)
    }

    /// Whether a question has to wait. An appointment waits for fewer things than the rest.
    pub(crate) fn engaged(&self, urgent: bool) -> bool {
        let asks = self.bubble.as_ref().is_some_and(|b| if urgent { b.urgent } else { b.asks() });
        let open = self.open && !(urgent && self.reads());
        let taken = asks || self.errand.as_ref().is_some_and(|e| e.held.is_some() || (e.waiting && !urgent));
        self.who.is_none() || open || self.aside || self.drag.is_some() || taken
    }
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
        if w.engaged(true) {
            return None;
        }
        let due = w.watch.due(&w.moment, &w.settings);
        if !matches!(due, Some((_, Due::Event { .. }))) && w.engaged(false) {
            return None;
        }
        let Some((key, due)) = due else {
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
        Some(Due::Home) => send_home(play),
        Some(Due::Breaks) => play.say("breakLines", 5000.),
        Some(Due::Water) if play.with(|w| w.who == Some(Helper::Raccoon)) => loot::offer_water(play),
        Some(Due::Water) => play.say("waterLines", 5000.),
        Some(Due::News(item)) => bring_news(play, item),
        None => {}
    }
}

/// She walks to the middle of the screen, or in quiet mode to her corner, and stays until somebody answers.
/// Every answer comes with what she says to it, and `then` hears which one it was. A question that is gone
/// before somebody answered counts as put off, which is the second one.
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
            w.g.target = w.quiet().then(|| w.corner());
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
    play.aside(async move {
        me.wait(ms).await;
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

fn bring_plan(play: &Play) {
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

/// A new version is out that only the user can install.
pub(crate) fn point_to(play: &Play, version: String, page: String) {
    if play.with(|w| w.engaged(false) || w.busy()) {
        return after(play, MINUTE, move |play| point_to(play, version, page));
    }
    let (text, open, later) = play.with(|w| (w.text("newer").replace("{version}", &version), w.text("open"), w.text("later")));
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
        watch.moved = at(120).unix - REST;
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
        Moment { unix, midnight: 1e12 - 720. * MINUTE, minute: 720 + minutes as u32, weekday: 3, month: 3, day: 14 }
    }

    fn event(id: &str, minutes: f64) -> Event {
        let start = noon(minutes).unix;
        Event { id: id.into(), title: id.into(), start, end: start + 30. * MINUTE, ..Event::default() }
    }

    fn clock(goose: &mut Goose, minutes: f64) -> Vec<Effect> {
        goose.input(Input::Clock(noon(minutes)));
        goose.step(16.)
    }

    fn plan(goose: &mut Goose, events: Vec<Event>) {
        goose.input(Input::Agenda { events, complete: true });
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
        goose.input(Input::Agenda { events: vec![], complete: false });
        clock(&mut goose, 1.);
        assert_eq!(asked(&goose), "");
    }

    #[test]
    fn a_calendar_out_of_reach_is_tried_again_soon_and_then_less_often() {
        let mut goose = reader();
        goose.step(16.);
        let asks = |effects: Vec<Effect>| effects.iter().any(|e| matches!(e, Effect::Agenda { .. }));
        let mut tries = vec![];
        goose.input(Input::Agenda { events: vec![], complete: false });
        for minute in 0..30 {
            if asks(clock(&mut goose, f64::from(minute))) {
                tries.push(minute);
                goose.input(Input::Agenda { events: vec![], complete: false });
            }
        }
        assert_eq!(tries, [1, 3, 7, 15, 25]);
        plan(&mut goose, vec![]);
        assert!(!asks(clock(&mut goose, 31.)) && asks(clock(&mut goose, 35.)));
    }
}
