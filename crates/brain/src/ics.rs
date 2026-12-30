//! Unfolds an iCalendar file into single appointments.

use std::collections::HashMap;
use std::rc::Rc;

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use icalendar::parser::{Component, Property, read_calendar, unfold};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};
use serde::Serialize;

/// A daily event from ten years ago takes 3650 steps to reach today.
const OCCURRENCES: usize = 20_000;
/// No event lasts longer, and dates stay within what can be calculated.
const CENTURY: Duration = Duration::days(36_525);

/// A single event of a calendar, with its times in milliseconds since 1970.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Appointment {
    pub id: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub all_day: bool,
}

#[derive(Clone)]
enum Zone {
    Known(Tz),
    /// Described in the file itself, by the changes of its clock in order.
    Own(Rc<Vec<Change>>),
}

struct Change {
    at: NaiveDateTime,
    before: Duration,
    after: Duration,
}

impl Zone {
    fn instant(&self, wall: NaiveDateTime) -> DateTime<Utc> {
        match self {
            // A time in the hour that summer time skips lies as far from the day before as any other.
            Zone::Known(tz) => match tz.from_local_datetime(&wall).earliest() {
                Some(time) => time.to_utc(),
                None => self.instant(wall - Duration::days(1)) + Duration::days(1),
            },
            Zone::Own(changes) => {
                let skipped = |c: &Change| (c.after - c.before).max(Duration::zero());
                let past = changes.partition_point(|c| c.at + skipped(c) <= wall);
                (wall - offset(changes, past)).and_utc()
            }
        }
    }

    fn wall(&self, instant: DateTime<Utc>) -> NaiveDateTime {
        match self {
            Zone::Known(tz) => instant.with_timezone(tz).naive_local(),
            Zone::Own(changes) => {
                let past = changes.partition_point(|c| (c.at - c.before).and_utc() <= instant);
                instant.naive_utc() + offset(changes, past)
            }
        }
    }
}

fn offset(changes: &[Change], past: usize) -> Duration {
    match past.checked_sub(1) {
        Some(last) => changes[last].after,
        None => changes.first().map_or(Duration::zero(), |c| c.before),
    }
}

/// The zones a file names, and the one for times without any.
struct Zones {
    here: Tz,
    named: HashMap<String, Zone>,
}

/// A time as somebody wrote it down.
#[derive(Clone)]
struct Moment {
    wall: NaiveDateTime,
    all_day: bool,
    zone: Zone,
}

impl Moment {
    fn read(text: &str, zone: Option<Zone>, here: Tz) -> Option<Self> {
        let here = Zone::Known(here);
        if let Ok(day) = NaiveDate::parse_from_str(text, "%Y%m%d") {
            return Some(Moment { wall: day.into(), all_day: true, zone: here });
        }
        let (text, zone) = match text.strip_suffix('Z') {
            Some(text) => (text, Zone::Known(Tz::UTC)),
            None => (text, zone.unwrap_or(here)),
        };
        Some(Moment { wall: NaiveDateTime::parse_from_str(text, "%Y%m%dT%H%M%S").ok()?, all_day: false, zone })
    }

    fn all(property: &Property, zones: &Zones) -> Vec<Self> {
        let zone = parameter(property, "TZID").and_then(|name| {
            let known = || name.parse().ok().map(|tz| Zone::Known(Tz::Tz(tz)));
            zones.named.get(name).cloned().or_else(known)
        });
        let values = property.val.as_str().split(',');
        // A period starts with the time that counts here.
        let starts = values.filter_map(|v| v.split('/').next());
        starts.filter_map(|text| Moment::read(text.trim(), zone.clone(), zones.here)).collect()
    }

    fn instant(&self) -> DateTime<Utc> {
        self.zone.instant(self.wall)
    }
}

fn parameter<'a>(property: &'a Property, name: &str) -> Option<&'a str> {
    let found = property.params.iter().find(|p| p.key == name)?;
    found.val.as_ref().map(|v| v.as_str())
}

fn text<'a>(component: &'a Component, name: &str) -> Option<&'a str> {
    component.find_prop(name).map(|p| p.val.as_str())
}

fn moments(component: &Component, name: &str, zones: &Zones) -> Vec<Moment> {
    let properties = component.properties.iter().filter(|p| p.name == name);
    properties.flat_map(|p| Moment::all(p, zones)).collect()
}

fn moment(component: &Component, name: &str, zones: &Zones) -> Option<Moment> {
    moments(component, name, zones).into_iter().next()
}

/// The times a component repeats at, on the clock of its start.
fn repeats(component: &Component, start: &Moment, zones: &Zones) -> impl Iterator<Item = NaiveDateTime> + use<> {
    // The rules count in the time of the wall clock, for which UTC stands in.
    let on_wall = |wall: NaiveDateTime| Tz::UTC.from_utc_datetime(&wall);
    let first = on_wall(start.wall);
    let here = |m: Moment| on_wall(start.zone.wall(m.instant()));
    let dates = moments(component, "RDATE", zones).into_iter().map(here);
    let mut set = RRuleSet::new(first).limit().set_rdates(dates.collect());
    let rules = component.properties.iter().filter(|p| p.name == "RRULE");
    for text in rules.map(|p| p.val.as_str()) {
        let Ok(mut rule) = text.parse::<RRule<Unvalidated>>() else {
            continue;
        };
        let until = text.split(';').find_map(|part| part.strip_prefix("UNTIL="));
        if let Some(until) = until.and_then(|t| Moment::read(t, Some(start.zone.clone()), zones.here)) {
            // Some programs end a series of times with a bare date and mean all of that day.
            let whole = until.all_day && !start.all_day;
            rule = rule.until(if whole { on_wall(until.wall + Duration::days(1) - Duration::seconds(1)) } else { here(until) });
        }
        if let Ok(rule) = rule.validate(first) {
            set = set.rrule(rule);
        }
    }
    // The start counts even where no rule leads to it.
    let start = start.wall;
    std::iter::once(start).chain(set.into_iter().map(|time| time.naive_utc()).filter(move |time| *time != start))
}

fn read_zones(file: &[Component], until: DateTime<Utc>, here: Tz) -> Zones {
    let zones = file.iter().filter(|c| c.name == "VTIMEZONE");
    let named = zones
        .filter_map(|zone| {
            let mut changes: Vec<Change> =
                zone.components.iter().filter_map(|part| read_changes(part, until.naive_utc())).flatten().collect();
            changes.sort_by_key(|c| c.at);
            Some((text(zone, "TZID")?.into(), Zone::Own(Rc::new(changes))))
        })
        .collect();
    Zones { here, named }
}

fn read_changes(part: &Component, until: NaiveDateTime) -> Option<Vec<Change>> {
    let none = Zones { here: Tz::UTC, named: HashMap::new() };
    let start = moment(part, "DTSTART", &none)?;
    let before = clock_offset(text(part, "TZOFFSETFROM")?)?;
    let after = clock_offset(text(part, "TZOFFSETTO")?)?;
    let start = Moment { zone: Zone::Own(Rc::new(vec![Change { at: start.wall, before, after: before }])), ..start };
    let times = repeats(part, &start, &none).take_while(|at| *at < until);
    Some(times.map(|at| Change { at, before, after }).collect())
}

fn clock_offset(text: &str) -> Option<Duration> {
    let digits = text.trim_start_matches(['+', '-']);
    let part = |at: usize| digits.get(at..at + 2)?.parse::<i64>().ok();
    let seconds = part(0)? * 3600 + part(2)? * 60 + part(4).unwrap_or(0);
    let sign = if text.starts_with('-') { -1 } else { 1 };
    Some(Duration::seconds(sign * seconds))
}

/// An event as the file describes it: a single one, a series, or what replaces one of a series.
struct Entry<'a> {
    component: &'a Component<'a>,
    uid: &'a str,
    start: Moment,
    length: Duration,
    /// The time in the series this stands for.
    replaces: Option<Moment>,
}

impl<'a> Entry<'a> {
    fn read(component: &'a Component, zones: &Zones) -> Option<Self> {
        let start = moment(component, "DTSTART", zones)?;
        let length = if let Some(end) = moment(component, "DTEND", zones) {
            start.zone.wall(end.instant()) - start.wall
        } else if let Some(length) = text(component, "DURATION") {
            let length: std::time::Duration = iso8601::duration(length).ok()?.into();
            Duration::from_std(length).ok().filter(|length| *length < CENTURY)?
        } else {
            Duration::days(start.all_day.into())
        };
        Some(Entry {
            component,
            uid: text(component, "UID").unwrap_or_default(),
            start,
            length,
            replaces: moment(component, "RECURRENCE-ID", zones),
        })
    }

    fn repeats(&self) -> bool {
        let names = ["RRULE", "RDATE"];
        names.iter().any(|n| self.component.find_prop(n).is_some())
    }

    fn and_all_later(&self) -> bool {
        let property = self.component.find_prop("RECURRENCE-ID");
        property.and_then(|p| parameter(p, "RANGE")) == Some("THISANDFUTURE")
    }

    fn at(&self, wall: NaiveDateTime) -> Option<Appointment> {
        if text(self.component, "STATUS") == Some("CANCELLED") {
            return None;
        }
        let start = self.start.zone.instant(wall).timestamp_millis();
        let end = self.start.zone.instant(wall + self.length);
        Some(Appointment {
            id: format!("{}/{start}", self.uid),
            title: text(self.component, "SUMMARY").unwrap_or_default().into(),
            start,
            end: end.timestamp_millis(),
            all_day: self.start.all_day,
        })
    }

    /// The single events of a series, with the replaced ones.
    fn unfold(&self, zones: &Zones, others: &[Entry], to: DateTime<Utc>) -> Vec<Appointment> {
        let replaced: HashMap<_, _> =
            others.iter().filter(|o| o.uid == self.uid).filter_map(|o| Some((o.replaces.as_ref()?.instant(), o))).collect();
        // A later one may have been moved ahead.
        let last = replaced.keys().max().map_or(to, |last| to.max(*last));
        let out = moments(self.component, "EXDATE", zones);
        let is_out = |wall: NaiveDateTime, at| {
            let same = |m: &Moment| m.instant() == at || (m.all_day && m.wall.date() == wall.date());
            out.iter().any(same)
        };
        let mut changed: Option<(&Entry, Duration)> = None;
        let mut found = Vec::new();
        for wall in repeats(self.component, &self.start, zones).take(OCCURRENCES) {
            let at = self.start.zone.instant(wall);
            if at > last {
                break;
            }
            if is_out(wall, at) {
                continue;
            }
            if let Some(other) = replaced.get(&at) {
                if other.and_all_later() {
                    changed = Some((other, other.start.wall - wall));
                }
                found.extend(other.at(other.start.wall));
            } else if let Some((other, shift)) = changed {
                found.extend(other.at(wall + shift));
            } else {
                found.extend(self.at(wall));
            }
        }
        found
    }
}

/// Everything in the file between two moments. A whole day begins at midnight `here`.
pub fn appointments(ics: &str, from: i64, to: i64, here: Tz) -> Result<Vec<Appointment>, String> {
    let ics = unfold(ics.trim_start());
    let file = read_calendar(&ics)?;
    let end = DateTime::from_timestamp_millis(to).ok_or("no such time")?;
    let zones = read_zones(&file.components, end + Duration::days(366), here);
    let events = file.components.iter().filter(|c| c.name == "VEVENT");
    let entries = events.filter_map(|c| Entry::read(c, &zones));
    let (others, series): (Vec<_>, Vec<_>) = entries.partition(|e| e.replaces.is_some());

    let mut found = Vec::new();
    for entry in &series {
        if entry.repeats() {
            found.extend(entry.unfold(&zones, &others, end));
        } else {
            found.extend(entry.at(entry.start.wall));
        }
    }
    // Somebody invited to a single date of a series gets only that one.
    let alone = others.iter().filter(|o| series.iter().all(|s| s.uid != o.uid));
    found.extend(alone.filter_map(|o| o.at(o.start.wall)));
    found.retain(|a| a.start < to && a.end.max(a.start + 1) > from);
    Ok(found)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn file(events: &[&[&str]]) -> String {
        let mut lines = vec!["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//test//EN"];
        for event in events {
            lines.push("BEGIN:VEVENT");
            lines.extend(*event);
            lines.push("END:VEVENT");
        }
        lines.extend(["END:VCALENDAR", ""]);
        lines.join("\r\n")
    }

    pub fn at(text: &str) -> i64 {
        let time = NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap();
        time.and_utc().timestamp_millis()
    }

    fn on(day: &str, ics: &str) -> Vec<(String, i64)> {
        let from = at(&format!("{day} 00:00"));
        let found = appointments(ics, from, from + 24 * 60 * 60 * 1000, Tz::LOCAL).unwrap();
        found.into_iter().map(|a| (a.title, a.start)).collect()
    }

    const STANDUP: &[&str] = &[
        "UID:standup",
        "SUMMARY:Stand-up",
        "DTSTART:20200106T100000Z",
        "DTEND:20200106T101500Z",
        "RRULE:FREQ=WEEKLY",
        "EXDATE:20270111T100000Z",
    ];
    const LATE: &[&str] =
        &["UID:standup", "SUMMARY:Stand-up, late", "RECURRENCE-ID:20270118T100000Z", "DTSTART:20270118T140000Z", "DTEND:20270118T141500Z"];
    const BERLIN: &str = "BEGIN:VTIMEZONE\r\nTZID:Home\r\n\
        BEGIN:DAYLIGHT\r\nDTSTART:19810329T020000\r\nTZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\n\
        RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\n\
        BEGIN:STANDARD\r\nDTSTART:19961027T030000\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\n\
        RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

    fn in_berlin(events: &[&[&str]]) -> String {
        let start = "PRODID:-//test//EN\r\n";
        file(events).replace(start, &format!("{start}{BERLIN}"))
    }

    #[test]
    fn a_repeating_event_shows_on_its_day_with_its_exceptions() {
        let ics = file(&[STANDUP, LATE]);
        let usual = ("Stand-up".into(), at("2027-01-04 10:00"));
        assert_eq!(on("2027-01-04", &ics), [usual]);
        assert_eq!(on("2027-01-11", &ics), []);
        let late = ("Stand-up, late".into(), at("2027-01-18 14:00"));
        assert_eq!(on("2027-01-18", &ics), [late]);
    }

    #[test]
    fn an_event_that_never_ends_does_not_hide_the_others() {
        let endless = ["UID:endless", "SUMMARY:Endless", "DTSTART:20270104T090000Z", "DURATION:P4000000Y"];
        let ics = file(&[&endless, STANDUP]);
        assert_eq!(on("2027-01-04", &ics), [("Stand-up".into(), at("2027-01-04 10:00"))]);
    }

    #[test]
    fn an_exception_changes_only_its_own_series() {
        let lunch = ["UID:lunch", "SUMMARY:Lunch", "DTSTART:20200106T100000Z", "RRULE:FREQ=WEEKLY"];
        let titles = on("2027-01-18", &file(&[&lunch, STANDUP, LATE]));
        let titles: Vec<&str> = titles.iter().map(|(title, _)| title.as_str()).collect();
        assert_eq!(titles, ["Lunch", "Stand-up, late"]);
    }

    #[test]
    fn a_later_event_moved_ahead_shows_where_it_went() {
        let early = ["UID:standup", "SUMMARY:Stand-up, early", "RECURRENCE-ID:20270118T100000Z", "DTSTART:20270115T100000Z"];
        let ics = file(&[STANDUP, &early]);
        let moved = ("Stand-up, early".into(), at("2027-01-15 10:00"));
        assert_eq!(on("2027-01-15", &ics), [moved]);
        assert_eq!(on("2027-01-18", &ics), []);
    }

    #[test]
    fn a_change_to_all_later_events_moves_them_too() {
        let moved = [
            "UID:standup",
            "SUMMARY:Stand-up, moved",
            "RECURRENCE-ID;RANGE=THISANDFUTURE:20270118T100000Z",
            "DTSTART:20270118T120000Z",
            "DTEND:20270118T121500Z",
        ];
        let ics = file(&[STANDUP, &moved]);
        let moved = |at| [("Stand-up, moved".to_string(), at)];
        assert_eq!(on("2027-01-18", &ics), moved(at("2027-01-18 12:00")));
        assert_eq!(on("2027-01-25", &ics), moved(at("2027-01-25 12:00")));
    }

    #[test]
    fn a_single_date_of_somebody_elses_series_shows() {
        let late = ("Stand-up, late".into(), at("2027-01-18 14:00"));
        assert_eq!(on("2027-01-18", &file(&[LATE])), [late]);
    }

    #[test]
    fn time_zones_come_from_the_file() {
        let zone = "BEGIN:VTIMEZONE\r\nTZID:Somewhere\r\nBEGIN:STANDARD\r\n\
            DTSTART:19700101T000000\r\nTZOFFSETFROM:+0500\r\nTZOFFSETTO:+0500\r\n\
            END:STANDARD\r\nEND:VTIMEZONE\r\nBEGIN:VEVENT";
        let call = ["UID:a", "SUMMARY:Call", "DTSTART;TZID=Somewhere:20270104T090000", "DTEND;TZID=Somewhere:20270104T100000"];
        let ics = file(&[&call]).replacen("BEGIN:VEVENT", zone, 1);
        let call = ("Call".into(), at("2027-01-04 04:00"));
        assert_eq!(on("2027-01-04", &ics), [call]);
    }

    #[test]
    fn a_series_keeps_its_hour_when_the_clock_changes() {
        let ics = in_berlin(&[&["UID:a", "SUMMARY:Call", "DTSTART;TZID=Home:20270104T090000", "RRULE:FREQ=DAILY;UNTIL=20270706T070000Z"]]);
        let call = |at| [("Call".to_string(), at)];
        assert_eq!(on("2027-01-04", &ics), call(at("2027-01-04 08:00")));
        assert_eq!(on("2027-07-06", &ics), call(at("2027-07-06 07:00")));
        assert_eq!(on("2027-07-07", &ics), []);
    }

    #[test]
    fn a_series_begins_with_its_start_whatever_its_rule_says() {
        let first = |rule: &str| on("2027-01-06", &file(&[&["UID:a", "SUMMARY:Call", "DTSTART:20270106T090000Z", rule]]));
        for rule in ["RDATE:20270111T090000Z", "RRULE:FREQ=WEEKLY;BYDAY=MO", "RRULE:FREQ=WEEKLY", "RRULE:FREQ=DAILY;UNTIL=20260101T000000Z"]
        {
            assert_eq!(first(rule), [("Call".into(), at("2027-01-06 09:00"))], "{rule}");
        }
        assert_eq!(first("EXDATE:20270106T090000Z\r\nRDATE:20270111T090000Z"), []);
    }

    #[test]
    fn a_series_that_ends_on_a_bare_date_still_has_that_day() {
        let ics = in_berlin(&[&["UID:a", "SUMMARY:Call", "DTSTART;TZID=Home:20270701T090000", "RRULE:FREQ=DAILY;UNTIL=20270706"]]);
        assert_eq!(on("2027-07-06", &ics), [("Call".into(), at("2027-07-06 07:00"))]);
        assert_eq!(on("2027-07-07", &ics), []);
    }

    #[test]
    fn hours_that_a_clock_change_skips_or_repeats_still_have_a_time() {
        let single = |start| in_berlin(&[&["UID:a", start]]);
        let skipped = single("DTSTART;TZID=Home:20270328T023000");
        assert_eq!(on("2027-03-28", &skipped)[0].1, at("2027-03-28 01:30"));
        let twice = single("DTSTART;TZID=Home:20271031T023000");
        assert_eq!(on("2027-10-31", &twice)[0].1, at("2027-10-31 00:30"));
    }

    #[test]
    fn a_well_known_zone_needs_no_description() {
        let ics = file(&[&["UID:a", "DTSTART;TZID=America/New_York:20270104T090000"]]);
        assert_eq!(on("2027-01-04", &ics)[0].1, at("2027-01-04 14:00"));
    }

    #[test]
    fn a_cancelled_event_stays_out() {
        let ics = file(&[&["UID:a", "DTSTART:20270104T090000Z", "STATUS:CANCELLED"]]);
        assert_eq!(on("2027-01-04", &ics), []);
    }

    #[test]
    fn a_whole_day_lasts_from_midnight_to_midnight_where_the_goose_lives() {
        let ics = file(&[&["UID:a", "SUMMARY:Birthday", "DTSTART;VALUE=DATE:20200105", "RRULE:FREQ=YEARLY", "EXDATE;VALUE=DATE:20280105"]]);
        let midnight = |day| {
            let day = NaiveDate::from_ymd_opt(2027, 1, day).unwrap();
            Zone::Known(Tz::LOCAL).instant(day.into()).timestamp_millis()
        };
        let found = appointments(&ics, midnight(5), midnight(6), Tz::LOCAL).unwrap();
        assert_eq!((found[0].start, found[0].end), (midnight(5), midnight(6)));
        assert!(found[0].all_day);
        let next = appointments(&ics, at("2028-01-01 00:00"), at("2028-01-31 00:00"), Tz::LOCAL);
        assert_eq!(next, Ok(vec![]));
    }

    #[test]
    fn a_whole_day_and_a_time_without_a_zone_are_those_of_whoever_asks() {
        let ics = file(&[&["UID:a", "DTSTART;VALUE=DATE:20270105"], &["UID:b", "DTSTART:20270105T090000"]]);
        let here = Tz::Tz("Europe/Berlin".parse().unwrap());
        let found = appointments(&ics, at("2027-01-04 23:00"), at("2027-01-05 23:00"), here).unwrap();
        let starts: Vec<i64> = found.iter().map(|a| a.start).collect();
        assert_eq!(starts, [at("2027-01-04 23:00"), at("2027-01-05 08:00")]);
        assert_eq!(found[0].end, at("2027-01-05 23:00"));
    }

    #[test]
    fn a_broken_file_says_so() {
        assert!(appointments("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n", 0, 1, Tz::LOCAL).is_err());
    }
}
