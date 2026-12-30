//! Reads feeds: RSS, Atom and JSON Feed.

use std::borrow::Cow;
use std::cmp::Reverse;
use std::sync::LazyLock;
use std::time::Duration;

use feed_rs::model::{Content, Entry, FeedType, Text};
use feed_rs::parser;
use futures_util::future::join_all;
use regex::{Regex, bytes};
use reqwest::header::{CACHE_CONTROL, HeaderMap, LOCATION};
use serde::Serialize;
use serde_json::json;
use url::{Position, Url};

use crate::calendar::{REDIRECTS, Trouble, plain};
use crate::host::Host;
use crate::problem::Problem;
use crate::settings::{Feed, Id};

const PATIENCE: Duration = Duration::from_secs(30);
/// Enough for a whole message. Some feeds have nothing but a title.
const TITLE: usize = 2000;
/// Enough of the text of an entry that has no title.
const EXCERPT: usize = 300;
const SOURCE: usize = 60;
/// The link of an entry that wants word back once it was read.
const REPLY: &str = "goose:reply";

/// What is in the feeds, and which of them could not be read.
#[derive(Debug, Serialize)]
pub struct News {
    pub feeds: Vec<Source>,
    pub troubles: Vec<Trouble>,
}

#[derive(Debug, Serialize)]
pub struct Source {
    /// The feed it is about.
    pub id: Id,
    /// What the user calls the feed, or else what it calls itself.
    pub source: String,
    /// The newest first.
    pub notices: Vec<Notice>,
    /// For how many seconds the feed says it stays as it is.
    pub again: u32,
}

#[derive(Debug, Serialize)]
pub struct Notice {
    pub id: String,
    pub title: String,
    pub link: Option<String>,
    pub letter: Option<Letter>,
}

/// An entry to read in full, whose feed wants to hear that it was read.
#[derive(Debug, Serialize)]
pub struct Letter {
    pub text: String,
    pub reply: String,
}

fn seconds(headers: &HeaderMap) -> u32 {
    let rules = headers.get(CACHE_CONTROL).and_then(|v| v.to_str().ok()).unwrap_or_default();
    rules.split(',').find_map(|rule| rule.trim().strip_prefix("max-age=")?.parse().ok()).unwrap_or_default()
}

/// The file there, and for how many seconds it stays as it is.
async fn get(host: &Host, mut at: Url) -> Result<(Vec<u8>, u32), Problem> {
    for _ in 0..=REDIRECTS {
        let silent = |_| Problem::no_answer(&at[Position::BeforeHost..Position::AfterPort]);
        let reply = host.web.get(at.clone()).timeout(PATIENCE).send().await.map_err(silent)?;
        match reply.status().as_u16() {
            200 => {
                let again = seconds(reply.headers());
                return Ok((reply.bytes().await.map_err(silent)?.into(), again));
            }
            300..=399 => {}
            401 | 403 => return Err(Problem::new("badLogin")),
            _ => break,
        }
        let Some(next) = reply.headers().get(LOCATION).and_then(|l| l.to_str().ok()) else { break };
        at = at.join(next)?;
    }
    Err(Problem::new("noFeed"))
}

/// The text on a single line, without its markup and not longer than so many characters.
fn line(text: &Text, longest: usize) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[a-zA-Z/!?][^>]*>").unwrap());
    let html = text.content_type.subty().as_str().contains("html");
    let bare = if html { plain(&TAG.replace_all(&text.content, " ")) } else { text.content.clone() };
    let line = bare.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(longest) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
    }
}

fn letter(entry: &Entry, home: &Url) -> Option<Letter> {
    let reply = entry.links.iter().find(|l| l.rel.as_deref() == Some(REPLY))?.href.clone();
    let Content { body: Some(text), .. } = entry.content.as_ref()? else { return None };
    // No feed gets to send her anywhere but home.
    (Url::parse(&reply).ok()?.origin() == home.origin()).then(|| Letter { text: text.trim().into(), reply })
}

fn notice(entry: Entry, home: &Url) -> Option<Notice> {
    let letter = letter(&entry, home);
    let filled = |line: &String| !line.is_empty();
    let body = entry.content.and_then(|c| Some(Text { content_type: c.content_type, src: None, content: c.body? }));
    let title = entry.title.map(|t| line(&t, TITLE)).filter(filled);
    let title = title.or_else(|| entry.summary.map(|t| line(&t, EXCERPT)).filter(filled));
    let title = title.or_else(|| body.map(|t| line(&t, EXCERPT)).filter(filled))?;
    let page = entry.links.iter().find(|l| l.rel.as_deref().is_none_or(|rel| rel == "alternate"));
    let link = page.map(|l| l.href.clone()).filter(|href| Url::parse(href).is_ok_and(|url| matches!(url.scheme(), "http" | "https")));
    Some(Notice { id: entry.id, title, link, letter })
}

/// Leaves out text elements with nothing in them, because one of those makes the parser give up the whole Atom feed.
fn without_blanks(file: &[u8]) -> Cow<'_, [u8]> {
    static BLANK: LazyLock<bytes::Regex> = LazyLock::new(|| {
        let text = "(?:title|subtitle|summary|content|rights)";
        bytes::Regex::new(&format!(r"<{text}(?:\s[^>]*)?(?:/>|>(?:\s|<!\[CDATA\[\s*\]\]>)*</{text}\s*>)")).unwrap()
    });
    BLANK.replace_all(file, &b""[..])
}

async fn read(feed: &Feed, host: &Host) -> Result<Source, Problem> {
    let address = host.key(&feed.id, "").await?;
    let home = Url::parse(address.trim())?;
    let (file, again) = get(host, home.clone()).await?;
    // Entries without an id get one made from this address, so it has to stay the same.
    let parser = parser::Builder::new().base_uri(Some(address.trim())).build();
    let mut found = parser.parse(&*without_blanks(&file)).map_err(|_| Problem::new("noFeed"))?;
    if matches!(found.feed_type, FeedType::RSS0 | FeedType::RSS1 | FeedType::RSS2) {
        // RSS cannot say what a title is written in, and many hold HTML.
        let titles = found.entries.iter_mut().filter_map(|e| e.title.as_mut());
        titles.chain(&mut found.title).for_each(|title| title.content_type = "text/html".parse().expect("a media type"));
    }
    let date = |e: &Entry| e.published.clone().or(e.updated.clone()).map(|d| d.timestamp());
    if found.entries.iter().all(|e| date(e).is_some()) {
        found.entries.sort_by_key(|e| Reverse(date(e)));
    }
    let title = || found.title.as_ref().map(|t| line(t, SOURCE)).unwrap_or_default();
    let source = if feed.name.is_empty() { title() } else { feed.name.clone() };
    let notices = found.entries.into_iter().filter_map(|entry| notice(entry, &home)).collect();
    Ok(Source { id: feed.id.clone(), source, notices, again })
}

/// Tells the feed that a letter of its was read, with whatever the reader has to say to it.
pub async fn reply(feed: &Feed, to: &str, note: &str, host: &Host) -> Result<(), Problem> {
    let home = Url::parse(host.key(&feed.id, "").await?.trim())?;
    let to = Url::parse(to)?;
    let silent = || Problem::no_answer(&home[Position::BeforeHost..Position::AfterPort]);
    if to.origin() != home.origin() {
        return Err(silent());
    }
    let sent = host.web.post(to).timeout(PATIENCE).json(&json!({ "note": note })).send().await;
    sent.ok().filter(|reply| reply.status().is_success()).map(drop).ok_or_else(silent)
}

pub async fn news(feeds: &[Feed], host: &Host) -> News {
    let mut news = News { feeds: Vec::new(), troubles: Vec::new() };
    let found = join_all(feeds.iter().map(|f| read(f, host))).await;
    for (feed, found) in feeds.iter().zip(found) {
        match found {
            Ok(source) => news.feeds.push(source),
            Err(problem) => news.troubles.push(Trouble { id: feed.id.clone(), problem }),
        }
    }
    news
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::http::{StatusCode, Uri};
    use axum::response::{IntoResponse, Response};
    use axum::routing::{get, post};
    use serde_json::{Value, json};

    use super::*;
    use crate::tests::{Keys, serve};

    const ATOM: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><id>board</id><title>Pond  board</title><updated>2027-01-04T09:00:00Z</updated>
        <entry><id>old</id><title>Bread</title><updated>2027-01-02T09:00:00Z</updated><link href="https://example.com/bread"/></entry>
        <entry><id>new</id><title type="html">&lt;b&gt;Corn&lt;/b&gt; &amp;amp; peas</title><updated>2027-01-03T09:00:00Z</updated>
            <link rel="edit" href="https://example.com/edit"/><link href="file:///etc/passwd"/></entry>
        <entry><id>blank</id><title> </title><updated>2027-01-01T09:00:00Z</updated></entry></feed>"#;

    const BLANKS: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><id>nest</id><title>Nest</title><subtitle type="text"></subtitle><rights/>
        <entry><id>egg</id><title>Egg</title><summary type="html"><![CDATA[]]></summary><content type="html" xml:base="https://example.com/">
            </content></entry></feed>"#;

    const RSS: &[u8] = b"<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?><rss version=\"2.0\"><channel><title>K\xe4se</title>
        <item><title>Gouda &amp; Brie</title><link>http://example.com/gouda</link></item><item><title>Edam</title></item></channel></rss>";

    const POSTS: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel><title>Pond</title>
        <item><guid>1</guid><description>&lt;p&gt;Quack &amp;amp; honk&lt;/p&gt;</description></item>
        <item><guid>2</guid><title><![CDATA[It&#8217;s <b>5 < 6</b>]]></title></item><item><guid>3</guid></item></channel></rss>"#;

    const JSON: &str = r#"{ "version": "https://jsonfeed.org/version/1.1", "title": "Nest", "items": [{ "id": "1", "title": "Egg", "content_text": "One" }, { "id": "2", "content_html": "<p>Two</p>" }] }"#;

    /// The second one would send her somewhere else.
    const LETTERS: &str = r#"<?xml version="1.0"?><feed xmlns="http://www.w3.org/2005/Atom"><id>board</id><title>Board</title>
        <entry><id>a</id><title>Answer</title><content type="text"># Is it done?

Yes &amp; no.</content><link rel="goose:reply" href="BASE/reply/a"/></entry>
        <entry><id>b</id><title>Trap</title><content type="text">Yes.</content><link rel="goose:reply" href="https://example.com/reply/b"/></entry></feed>"#;

    async fn site(uri: Uri) -> Response {
        match uri.path() {
            "/atom" => ATOM.into_response(),
            "/blanks" => BLANKS.into_response(),
            "/rss" => RSS.into_response(),
            "/posts" => POSTS.into_response(),
            "/json" => JSON.into_response(),
            "/moved" => (StatusCode::FOUND, [("location", "/atom")]).into_response(),
            "/circle" => (StatusCode::FOUND, [("location", "/circle")]).into_response(),
            "/page" => "<html><body>Honk</body></html>".into_response(),
            "/private" => StatusCode::UNAUTHORIZED.into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    }

    async fn follow(path: &str, name: &str) -> Value {
        let base = serve(Router::new().fallback(site)).await;
        let host = Host::server(Keys::with([("feed", &format!("{base}{path}"))]));
        let feed = serde_json::from_value(json!({ "id": "feed", "name": name })).unwrap();
        json!(news(&[feed], &host).await)
    }

    #[tokio::test]
    async fn an_atom_feed_is_read_with_the_newest_entry_first() {
        let notices = json!([
            { "id": "new", "title": "Corn & peas", "link": null, "letter": null },
            { "id": "old", "title": "Bread", "link": "https://example.com/bread", "letter": null },
        ]);
        let feed = json!({ "id": "feed", "source": "Pond board", "notices": notices, "again": 0 });
        assert_eq!(follow("/atom", "").await, json!({ "feeds": [feed], "troubles": [] }));
    }

    #[tokio::test]
    async fn empty_texts_do_not_spoil_a_feed() {
        let feed = json!({ "id": "feed", "source": "Nest", "notices": [{ "id": "egg", "title": "Egg", "link": null, "letter": null }], "again": 0 });
        assert_eq!(follow("/blanks", "").await, json!({ "feeds": [feed], "troubles": [] }));
    }

    #[tokio::test]
    async fn an_rss_feed_is_read_in_its_own_encoding() {
        let news = follow("/rss", "").await;
        let feed = &news["feeds"][0];
        assert_eq!(feed["source"], "Käse");
        assert_eq!(feed["notices"][0]["title"], "Gouda & Brie");
        assert_eq!(feed["notices"][0]["link"], "http://example.com/gouda");
        assert_eq!(feed["notices"][1]["title"], "Edam");
    }

    #[tokio::test]
    async fn an_entry_without_a_title_goes_by_its_text_and_markup_in_a_title_is_left_out() {
        let news = follow("/posts", "").await;
        let titles: Vec<&Value> = news["feeds"][0]["notices"].as_array().unwrap().iter().map(|n| &n["title"]).collect();
        assert_eq!(titles, ["Quack & honk", "It’s 5 < 6"]);
    }

    #[tokio::test]
    async fn entries_without_an_id_go_by_the_same_one_every_time() {
        let base = serve(Router::new().fallback(site)).await;
        let host = Host::server(Keys::with([("feed", &format!("{base}/rss"))]));
        let feeds = [Feed { id: Id::Text("feed".into()), ..Feed::default() }];
        let ids = |news: News| news.feeds[0].notices.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
        let (first, second) = (ids(news(&feeds, &host).await), ids(news(&feeds, &host).await));
        assert_eq!(first, second);
        assert_ne!(first[0], first[1]);
    }

    /// A board with letters that takes one kind of answer.
    async fn board() -> (Host, Feed, String) {
        let letters = async |headers: HeaderMap| {
            let base = format!("http://{}", headers["host"].to_str().unwrap());
            ([(CACHE_CONTROL, "private, max-age=20")], LETTERS.replace("BASE", &base))
        };
        let read = async |body: String| if body == r#"{"note":"Good"}"# { StatusCode::OK } else { StatusCode::BAD_REQUEST };
        let base = serve(Router::new().route("/feed", get(letters)).route("/reply/a", post(read))).await;
        let host = Host::server(Keys::with([("feed", &format!("{base}/feed"))]));
        (host, serde_json::from_value(json!({ "id": "feed" })).unwrap(), base)
    }

    #[tokio::test]
    async fn a_letter_comes_whole_and_its_answer_only_goes_home() {
        let (host, feed, base) = board().await;
        let news = json!(news(&[feed], &host).await);
        let found = &news["feeds"][0];
        assert_eq!(found["again"], 20);
        assert_eq!(found["notices"][0]["letter"], json!({ "text": "# Is it done?\n\nYes & no.", "reply": format!("{base}/reply/a") }));
        assert_eq!((&found["notices"][1]["title"], &found["notices"][1]["letter"]), (&json!("Trap"), &Value::Null));
    }

    #[tokio::test]
    async fn a_feed_learns_which_version_reads_it() {
        let agent = async |headers: HeaderMap| ATOM.replace("Bread", headers["user-agent"].to_str().unwrap());
        let base = serve(Router::new().route("/feed", get(agent))).await;
        let host = Host::server(Keys::with([("feed", &format!("{base}/feed"))]));
        let news = news(&[serde_json::from_value(json!({ "id": "feed" })).unwrap()], &host).await;
        assert_eq!(news.feeds[0].notices[1].title, concat!("desktop-goose-unleashed/", env!("CARGO_PKG_VERSION")));
    }

    #[tokio::test]
    async fn the_word_back_arrives_or_it_is_a_trouble() {
        let (host, feed, base) = board().await;
        let answer = async |path: &str, note| reply(&feed, path, note, &host).await.is_ok();
        assert!(answer(&format!("{base}/reply/a"), "Good").await);
        assert!(!answer(&format!("{base}/reply/a"), "Bad").await);
        assert!(!answer("https://example.com/reply/a", "Good").await);
    }

    #[tokio::test]
    async fn a_json_feed_and_one_that_moved_are_read_too() {
        let json = follow("/json", "").await;
        assert_eq!((&json["feeds"][0]["notices"][0]["title"], &json["feeds"][0]["notices"][1]["title"]), (&json!("Egg"), &json!("Two")));
        assert_eq!(follow("/moved", "").await["feeds"][0]["source"], "Pond board");
    }

    #[tokio::test]
    async fn the_name_from_the_settings_wins() {
        assert_eq!(follow("/atom", "Sir Booh").await["feeds"][0]["source"], "Sir Booh");
    }

    #[tokio::test]
    async fn what_is_no_feed_is_a_trouble() {
        for (path, problem) in [("/page", "noFeed"), ("/gone", "noFeed"), ("/circle", "noFeed"), ("/private", "badLogin")] {
            let news = follow(path, "").await;
            assert_eq!(news, json!({ "feeds": [], "troubles": [{ "id": "feed", "problem": problem, "params": {} }] }), "{path}");
        }
    }

    #[test]
    fn a_long_title_is_cut() {
        let text = |content: &str| Text { content_type: "text/plain".parse().unwrap(), src: None, content: content.into() };
        assert_eq!(line(&text("Ä quack\n of  geese"), 7), "Ä quack…");
        assert_eq!(line(&text("Ä quack"), 7), "Ä quack");
        let message = "honk ".repeat(300);
        let entry = Entry { title: Some(text(&message)), ..Entry::default() };
        assert_eq!(notice(entry, &Url::parse("https://example.com").unwrap()).unwrap().title, message.trim());
    }
}
