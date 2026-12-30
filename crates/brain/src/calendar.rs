//! Reads calendars, from a CalDAV server or from a link to an .ics file.

use std::sync::LazyLock;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use chrono::DateTime;
use futures_util::future::join_all;
use regex::{Captures, Regex, bytes};
use reqwest::Method;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, LOCATION};
use rrule::Tz;
use serde::Serialize;
use url::{Position, Url};

use crate::host::{Host, Reply, fetch};
use crate::ics::{Appointment, appointments};
use crate::problem::Problem;
use crate::settings::{Calendar, Id};

pub(crate) const REDIRECTS: usize = 5;

fn server(client: &str) -> Option<&'static str> {
    Some(match client {
        "icloud" => "https://caldav.icloud.com/",
        "fastmail" => "https://caldav.fastmail.com/",
        "gmx" => "https://caldav.gmx.net/",
        "infomaniak" => "https://sync.infomaniak.com/",
        "yahoo" => "https://caldav.calendar.yahoo.com/",
        "zoho" => "https://calendar.zoho.com/caldav/",
        _ => return None,
    })
}

// Where a server keeps its calendars when it does not answer at the well-known address.
fn door(client: &str) -> Option<&'static str> {
    Some(match client {
        "baikal" => "/dav.php/",
        "nextcloud" | "owncloud" => "/remote.php/dav/",
        "sogo" => "/SOGo/dav/",
        "synology" => "/caldav.php/",
        _ => return None,
    })
}

/// The password goes to the server it was typed in for and to hosts below it. iCloud keeps each
/// account on a sibling of the address everybody starts at.
fn trusted(home: &Url, to: &Url) -> bool {
    if home.origin() == to.origin() {
        return true;
    }
    let (Some(a), Some(b)) = (home.host_str(), to.host_str()) else {
        return false;
    };
    let apple = |name: &str| name.ends_with(".icloud.com");
    let below = b == a || b.ends_with(&format!(".{a}"));
    to.scheme() == "https" && (below || (apple(a) && apple(b)))
}

struct Account {
    home: Url,
    login: String,
}

/// A WebDAV request, or a plain GET.
struct Ask<'a> {
    method: &'a str,
    depth: &'a str,
    body: String,
}

impl Default for Ask<'_> {
    fn default() -> Self {
        Ask { method: "GET", depth: "", body: String::new() }
    }
}

/// Follows redirects by hand, because the password must not go wherever they point.
async fn send(host: &Host, mut at: Url, what: &Ask<'_>, account: Option<&Account>) -> Result<(Reply, Url), Problem> {
    let method = Method::from_bytes(what.method.as_bytes()).map_err(Problem::said)?;
    for _ in 0..=REDIRECTS {
        let mut request = host.web.request(method.clone(), at.clone());
        if !what.body.is_empty() {
            request = request.header(CONTENT_TYPE, "application/xml; charset=utf-8").header("depth", what.depth).body(what.body.clone());
        }
        if let Some(account) = account.filter(|a| trusted(&a.home, &at)) {
            request = request.header(AUTHORIZATION, &account.login);
        }
        let reply = fetch(request).await.map_err(|_| Problem::no_answer(&at[Position::BeforeHost..Position::AfterPort]))?;
        match reply.status {
            401 | 403 => return Err(Problem::new("badLogin")),
            300..=399 => {}
            _ => return Ok((reply, at)),
        }
        let next = reply.headers.get(LOCATION).and_then(|l| l.to_str().ok());
        at = at.join(next.ok_or_else(|| Problem::new("noCalendar"))?)?;
    }
    Err(Problem::new("noCalendar"))
}

// Servers use whatever prefixes they like and let through characters that no XML parser takes,
// so only the names of the elements count.
fn all(xml: &str, name: &str) -> Vec<String> {
    let prefix = r"(?:[\w-]+:)?";
    let pattern = format!(r"(?s)<{prefix}{name}(?:\s[^>]*)?>(.*?)</{prefix}{name}>");
    let element = Regex::new(&pattern).unwrap();
    let found = element.captures_iter(xml);
    found.map(|found| found[1].to_string()).collect()
}

fn first(xml: &str, name: &str) -> String {
    all(xml, name).into_iter().next().unwrap_or_default()
}

fn has(xml: &str, name: &str) -> bool {
    let element = Regex::new(&format!(r"<(?:[\w-]+:)?{name}[\s/>]")).unwrap();
    element.is_match(xml)
}

/// The character behind a name of XML or one of the common ones of HTML.
fn named(name: &str) -> Option<char> {
    /// From U+00A0 to U+00FF, in their order.
    const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 \
        acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig \
        Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave \
        Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave \
        iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
    Some(match name {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        "ndash" => '\u{2013}',
        "mdash" => '\u{2014}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "sbquo" => '\u{201a}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "bdquo" => '\u{201e}',
        "bull" => '\u{2022}',
        "hellip" => '\u{2026}',
        "euro" => '\u{20ac}',
        "trade" => '\u{2122}',
        _ => ('\u{a0}'..).zip(LATIN.split_whitespace()).find(|(_, known)| *known == name)?.0,
    })
}

pub(crate) fn plain(xml: &str) -> String {
    static ESCAPED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<!\[CDATA\[(.*?)\]\]>|&#x([\da-f]+);|&#(\d+);|&(\w+);").unwrap());
    let character = |code: &str, base| {
        let code = u32::from_str_radix(code, base).ok();
        code.and_then(char::from_u32).map_or(String::new(), String::from)
    };
    let replace = |found: &Captures| {
        if let Some(raw) = found.get(1) {
            return raw.as_str().into();
        }
        if let Some(code) = found.get(2) {
            return character(code.as_str(), 16);
        }
        if let Some(code) = found.get(3) {
            return character(code.as_str(), 10);
        }
        named(&found[4]).map_or_else(|| found[0].into(), String::from)
    };
    ESCAPED.replace_all(xml, replace).into_owned()
}

/// One entry of a multistatus answer.
struct Found {
    xml: String,
    url: Url,
    /// Where the server that sent it was in the end.
    at: Url,
}

impl Found {
    fn is_calendar(&self) -> bool {
        static EVENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"name=["']VEVENT["']"#).unwrap());
        has(&first(&self.xml, "resourcetype"), "calendar") && (!has(&self.xml, "comp") || EVENTS.is_match(&self.xml))
    }
}

const NAMESPACES: &str = r#"xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav""#;
const KIND: &[&str] = &["d:resourcetype", "c:supported-calendar-component-set"];

async fn look(host: &Host, url: &Url, account: &Account, depth: &str, props: &[&str]) -> Result<Vec<Found>, Problem> {
    let props: String = props.iter().map(|p| format!("<{p}/>")).collect();
    let what = Ask { method: "PROPFIND", depth, body: format!("<d:propfind {NAMESPACES}><d:prop>{props}</d:prop></d:propfind>") };
    let (reply, at) = send(host, url.clone(), &what, Some(account)).await?;
    if reply.status != 207 {
        return Ok(Vec::new());
    }
    let entries = all(&reply.text, "response").into_iter();
    entries.map(|xml| Ok(Found { url: at.join(plain(&first(&xml, "href")).trim())?, at: at.clone(), xml })).collect()
}

async fn pointer(host: &Host, url: &Url, account: &Account, prop: &str) -> Result<Option<Url>, Problem> {
    let found = look(host, url, account, "0", &[prop]).await?;
    let Some(found) = found.first() else {
        return Ok(None);
    };
    let name = prop.split(':').next_back().unwrap_or(prop);
    let href = first(&first(&found.xml, name), "href");
    if href.is_empty() {
        return Ok(None);
    }
    Ok(Some(found.at.join(plain(&href).trim())?))
}

async fn calendars_on(host: &Host, account: &Account, client: &str) -> Result<Vec<Url>, Problem> {
    let start = &account.home;
    let own = look(host, start, account, "0", KIND).await?;
    if own.iter().any(Found::is_calendar) {
        return Ok(vec![start.clone()]);
    }
    let mut doors = vec![start.clone(), start.join("/.well-known/caldav")?];
    if let Some(path) = door(client) {
        doors.push(start.join(path)?);
    }
    for door in doors {
        let principal = pointer(host, &door, account, "d:current-user-principal").await?;
        let Some(principal) = principal else { continue };
        let home = pointer(host, &principal, account, "c:calendar-home-set").await?;
        let Some(home) = home else { continue };
        let found = look(host, &home, account, "1", KIND).await?;
        let calendars = found.into_iter().filter(Found::is_calendar);
        return Ok(calendars.map(|c| c.url).collect());
    }
    Ok(Vec::new())
}

fn stamp(ms: i64) -> String {
    let time = DateTime::from_timestamp_millis(ms).unwrap_or_default();
    time.format("%Y%m%dT%H%M%SZ").to_string()
}

/// The events of an account, each as a file, and what kept some of them out of reach.
async fn over_dav(calendar: &Calendar, password: &str, from: i64, to: i64, host: &Host) -> Result<(Vec<String>, Option<Problem>), Problem> {
    let login = BASE64_STANDARD.encode(format!("{}:{password}", calendar.user));
    let account = Account { home: Url::parse(server(&calendar.client).unwrap_or(&calendar.address))?, login: format!("Basic {login}") };
    let urls = calendars_on(host, &account, &calendar.client).await?;
    if urls.is_empty() {
        return Err(Problem::new("noCalendar"));
    }
    let (start, end) = (stamp(from), stamp(to));
    let what = Ask {
        method: "REPORT",
        depth: "1",
        body: format!(
            r#"<c:calendar-query {NAMESPACES}><d:prop><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{start}" end="{end}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#
        ),
    };
    let ask = |url| send(host, url, &what, Some(&account));
    let (mut files, mut read, mut refused, mut trouble) = (Vec::new(), false, None, None);
    for reply in join_all(urls.into_iter().map(ask)).await {
        match reply {
            Ok((reply, _)) if reply.status == 207 => {
                read = true;
                files.extend(all(&reply.text, "calendar-data").iter().map(|file| plain(file)));
            }
            Ok((reply, _)) if matches!(reply.status, 429 | 500..) => trouble = Some(Problem::new("noCalendar")),
            Ok(_) => refused = Some(Problem::new("noCalendar")),
            Err(problem) if problem.id == "badLogin" => refused = Some(problem),
            Err(problem) => trouble = Some(problem),
        }
    }
    // Among calendars that others share there can be some nobody may read.
    Ok((files, trouble.or(refused.filter(|_| !read))))
}

async fn over_link(link: &str, host: &Host) -> Result<Vec<String>, Problem> {
    static WEBCAL: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)^webcals?:").unwrap());
    let link = WEBCAL.replace(link.trim(), "https:");
    let (reply, _) = send(host, Url::parse(&link)?, &Ask::default(), None).await?;
    if reply.status != 200 || !reply.text.contains("BEGIN:VCALENDAR") {
        return Err(Problem::new("noCalendar"));
    }
    // Lines are folded by their bytes, also between those of one character.
    static FOLD: LazyLock<bytes::Regex> = LazyLock::new(|| bytes::Regex::new(r"\r?\n[ \t]").unwrap());
    let ics = FOLD.replace_all(&reply.bytes, &b""[..]);
    Ok(vec![String::from_utf8_lossy(&ics).trim_start_matches('\u{feff}').into()])
}

type Read = (Vec<Appointment>, Option<Problem>);

async fn read(calendar: &Calendar, from: i64, to: i64, here: Tz, host: &Host) -> Result<Read, Problem> {
    let secret = host.key(&calendar.id, "").await?;
    if secret.is_empty() {
        return Err(Problem::new("badLogin"));
    }
    let (files, trouble) = if calendar.user.is_empty() {
        (over_link(&secret, host).await?, None)
    } else {
        over_dav(calendar, &secret, from, to, host).await?
    };
    let (read, broken): (Vec<_>, Vec<_>) = files.iter().map(|file| appointments(file, from, to, here)).partition(Result::is_ok);
    let broken = broken.into_iter().find_map(Result::err).filter(|_| read.is_empty()).map(Problem::said);
    Ok((read.into_iter().flatten().flatten().collect(), trouble.or(broken)))
}

/// What is in the calendars, and which of them could not be read.
#[derive(Debug, Serialize)]
pub struct Agenda {
    pub events: Vec<Entry>,
    pub troubles: Vec<Trouble>,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    /// The connection it comes from.
    pub calendar: Id,
    #[serde(flatten)]
    pub appointment: Appointment,
}

#[derive(Debug, Serialize)]
pub struct Trouble {
    /// The connection it is about.
    pub id: Id,
    #[serde(flatten)]
    pub problem: Problem,
}

/// Everything between two moments, in milliseconds since 1970. `zone` names the time zone of whoever asks, and
/// without one it is that of this computer.
pub async fn agenda(calendars: &[Calendar], from: i64, to: i64, zone: &str, host: &Host) -> Agenda {
    let here = zone.parse().map_or(Tz::LOCAL, Tz::Tz);
    let mut events = Vec::new();
    let mut troubles = Vec::new();
    let found = join_all(calendars.iter().map(|c| read(c, from, to, here, host))).await;
    for (calendar, found) in calendars.iter().zip(found) {
        match found {
            Ok((found, problem)) => {
                events.extend(found.into_iter().map(|appointment| Entry { calendar: calendar.id.clone(), appointment }));
                troubles.extend(problem.map(|problem| Trouble { id: calendar.id.clone(), problem }));
            }
            Err(problem) => troubles.push(Trouble { id: calendar.id.clone(), problem }),
        }
    }
    // The same event can be in several calendars.
    events.sort_by(|Entry { appointment: a, .. }, Entry { appointment: b, .. }| (a.start, &a.id).cmp(&(b.start, &b.id)));
    events.dedup_by(|a, b| a.appointment.id == b.appointment.id);
    Agenda { events, troubles }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, Method, StatusCode, Uri};
    use axum::response::{IntoResponse, Response};
    use serde_json::{Value, json};

    use super::*;
    use crate::ics::tests::{at, file};
    use crate::tests::{Keys, serve};

    const DENTIST: &[&str] = &["UID:dentist", "SUMMARY:Dentist & coffee", "DTSTART:20270104T090000Z", "DTEND:20270104T093000Z"];

    type Seen = Arc<Mutex<Vec<String>>>;

    /// More calendars of an account, with the status they answer with when somebody asks for their events.
    type More = &'static [(&'static str, u16)];

    /// A small CalDAV server: the well-known address points to the principal, that one to its
    /// collections.
    async fn dav(State((seen, more)): State<(Seen, More)>, method: Method, uri: Uri, headers: HeaderMap) -> Response {
        seen.lock().unwrap().push(format!("{method} {uri}"));
        match uri.path() {
            "/secret.ics" => return file(&[DENTIST]).into_response(),
            "/folded.ics" => {
                let ics = file(&[DENTIST]).replace("Dentist & coffee", "Fr#hst#ck").into_bytes();
                return ics.split(|b| *b == b'#').collect::<Vec<_>>().join(&b"\xc3\r\n \xbc"[..]).into_response();
            }
            "/page" => return "<html></html>".into_response(),
            _ => {}
        }
        let login = BASE64_STANDARD.encode("jürgen:quack");
        if headers.get("authorization").is_none_or(|a| *a != *format!("Basic {login}")) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        let one = |href: &str, prop: &str| {
            format!("<d:response><d:href>{href}</d:href><d:propstat><d:prop>{prop}</d:prop></d:propstat></d:response>")
        };
        let kind = |comp: &str| {
            format!(
                r#"<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><cal:supported-calendar-component-set><cal:comp name="{comp}"/></cal:supported-calendar-component-set>"#
            )
        };
        if let Some((_, status)) = more.iter().find(|(name, status)| *status != 207 && uri.path() == format!("/dav/home/{name}/")) {
            return StatusCode::from_u16(*status).unwrap().into_response();
        }
        let entries = match uri.path() {
            "/.well-known/caldav" => {
                return (StatusCode::MOVED_PERMANENTLY, [("location", "/dav/")]).into_response();
            }
            "/dav/" => one("/dav/", "<d:current-user-principal><d:href>/dav/me/</d:href></d:current-user-principal>"),
            "/dav/me/" => one("/dav/me/", "<cal:calendar-home-set><d:href>/dav/home/</d:href></cal:calendar-home-set>"),
            "/dav/home/" => [
                one("/dav/home/", "<d:resourcetype><d:collection/></d:resourcetype>"),
                one("/dav/home/work/", &kind("VEVENT")),
                one("/dav/home/todo/", &kind("VTODO")),
            ]
            .into_iter()
            .chain(more.iter().map(|(name, _)| one(&format!("/dav/home/{name}/"), &kind("VEVENT"))))
            .collect(),
            "/dav/home/broken/" => {
                let data = file(&[&["UID:broken", "Hello world"]]);
                one("/dav/home/broken/1.ics", &format!("<cal:calendar-data>{data}</cal:calendar-data>"))
            }
            _ if method.as_str() == "REPORT" => {
                let data = file(&[DENTIST]).replace('&', "&amp;");
                let data = format!("<cal:calendar-data>{data}</cal:calendar-data>");
                one("/dav/home/work/1.ics", &data)
            }
            _ => return StatusCode::NOT_FOUND.into_response(),
        };
        let body = format!(
            r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">{entries}</d:multistatus>"#
        );
        (StatusCode::MULTI_STATUS, body).into_response()
    }

    async fn day(calendars: Value) -> (Agenda, Vec<String>) {
        day_with(&[], calendars).await
    }

    async fn day_with(more: More, calendars: Value) -> (Agenda, Vec<String>) {
        let seen = Seen::default();
        let base = serve(Router::new().fallback(dav).with_state((seen.clone(), more))).await;
        let mut calendars: Vec<Calendar> = serde_json::from_value(calendars).unwrap();
        for calendar in &mut calendars {
            calendar.address = format!("{base}/");
        }
        let host = Host::server(Keys::with([
            ("dav", "quack"),
            ("wrong", "honk"),
            ("link", &format!("{base}/secret.ics")),
            ("folded", &format!("{base}/folded.ics")),
            ("page", &format!("{base}/page")),
        ]));
        let (monday, tuesday) = (at("2027-01-04 00:00"), at("2027-01-05 00:00"));
        let agenda = agenda(&calendars, monday, tuesday, "", &host).await;
        let seen = seen.lock().unwrap().clone();
        (agenda, seen)
    }

    #[tokio::test]
    async fn a_caldav_server_is_found_from_its_bare_address_and_lists_of_tasks_are_left_alone() {
        let (agenda, seen) = day(json!([{ "id": "dav", "client": "caldav", "user": "jürgen" }])).await;
        let start = at("2027-01-04 09:00");
        let dentist = json!({
            "calendar": "dav",
            "id": format!("dentist/{start}"),
            "title": "Dentist & coffee",
            "start": start,
            "end": at("2027-01-04 09:30"),
            "allDay": false,
        });
        assert_eq!(json!(agenda), json!({ "events": [dentist], "troubles": [] }));
        let reports: Vec<_> = seen.iter().filter(|s| s.starts_with("REPORT")).collect();
        assert_eq!(reports, ["REPORT /dav/home/work/"]);
    }

    #[tokio::test]
    async fn a_calendar_that_fails_does_not_take_the_others_with_it() {
        let (agenda, _) = day(json!([
            { "id": "wrong", "client": "caldav", "user": "jürgen" },
            { "id": "link", "client": "link" },
            { "id": "page", "client": "link" },
            { "id": 4, "client": "link" },
        ]))
        .await;
        assert_eq!(agenda.events.len(), 1);
        let troubles = json!([
            { "id": "wrong", "problem": "badLogin", "params": {} },
            { "id": "page", "problem": "noCalendar", "params": {} },
            { "id": 4, "problem": "badLogin", "params": {} },
        ]);
        assert_eq!(json!(agenda.troubles), troubles);
    }

    #[tokio::test]
    async fn the_same_event_in_two_calendars_shows_once() {
        let (agenda, _) = day(json!([
            { "id": "dav", "client": "caldav", "user": "jürgen" },
            { "id": "link", "client": "link" },
        ]))
        .await;
        assert_eq!(agenda.events.len(), 1);
    }

    #[tokio::test]
    async fn a_calendar_that_is_out_of_order_is_a_trouble_and_the_others_of_its_account_still_count() {
        let account = json!([{ "id": "dav", "client": "caldav", "user": "jürgen" }]);
        for status in [&[("busy", 503)], &[("busy", 429)]] {
            let (agenda, _) = day_with(status, account.clone()).await;
            assert_eq!(agenda.events.len(), 1);
            assert_eq!(json!(agenda.troubles), json!([{ "id": "dav", "problem": "noCalendar", "params": {} }]));
        }
    }

    #[tokio::test]
    async fn a_calendar_nobody_may_read_and_an_event_that_makes_no_sense_are_left_out() {
        let account = json!([{ "id": "dav", "client": "caldav", "user": "jürgen" }]);
        let (agenda, _) = day_with(&[("shared", 403), ("broken", 207)], account).await;
        assert_eq!((agenda.events.len(), agenda.troubles.len()), (1, 0));
    }

    #[tokio::test]
    async fn a_line_may_be_folded_in_the_middle_of_a_letter() {
        let (agenda, _) = day(json!([{ "id": "folded", "client": "link" }])).await;
        assert_eq!(agenda.events[0].appointment.title, "Frühstück");
    }

    #[test]
    fn a_password_goes_only_to_the_same_server_and_hosts_below_it() {
        let trusts = |home: &str, to: &str| trusted(&Url::parse(home).unwrap(), &Url::parse(to).unwrap());
        let icloud = "https://caldav.icloud.com";
        assert!(trusts(icloud, "https://p34-caldav.icloud.com"));
        assert!(!trusts(icloud, "https://icloud.com.example"));
        let home = "https://example.co.uk";
        assert!(trusts(home, home));
        assert!(trusts(home, "https://cloud.example.co.uk"));
        assert!(!trusts(home, "https://other.co.uk"));
        assert!(!trusts(home, "http://example.co.uk"));
    }

    #[tokio::test]
    async fn a_password_does_not_follow_a_redirect_to_a_strange_server() {
        async fn strange(State(seen): State<Seen>, headers: HeaderMap) -> StatusCode {
            let login = headers.contains_key("authorization");
            seen.lock().unwrap().push(login.to_string());
            StatusCode::MULTI_STATUS
        }
        let seen = Seen::default();
        let there = serve(Router::new().fallback(strange).with_state(seen.clone())).await;
        let redirect = (StatusCode::FOUND, [("location", there)]);
        let here = serve(Router::new().fallback(redirect)).await;
        let calendar = json!({ "id": "dav", "client": "caldav", "address": here, "user": "me" });
        let host = Host::server(Keys::with([("dav", "quack")]));
        agenda(&[serde_json::from_value(calendar).unwrap()], 0, 1, "", &host).await;
        let seen = seen.lock().unwrap();
        assert!(!seen.is_empty() && seen.iter().all(|login| login == "false"));
    }

    #[test]
    fn escaped_text_is_read_as_it_was_meant() {
        let text = "&lt;a&gt; &#38;&#x26; <![CDATA[&lt;]]> &amp;lt;";
        assert_eq!(plain(text), "<a> && &lt; &lt;");
        assert_eq!(plain("Caf&eacute;&nbsp;&ndash; AT&T; &yuml;"), "Café\u{a0}– AT&T; ÿ");
    }
}
