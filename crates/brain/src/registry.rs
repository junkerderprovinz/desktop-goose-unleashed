//! The public directory of MCP servers.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::host::{Host, fetch};
use crate::paths::quoted;
use crate::problem::Problem;

const DIRECTORY: &str = "https://registry.modelcontextprotocol.io";
const PAGES: usize = 3;
const MOST: usize = 18;

/// A tool from the directory that the goose can use.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Found {
    pub id: String,
    pub title: String,
    /// Whether the vendor itself publishes it.
    pub best: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(flatten)]
    pub way: Way,
    pub asks: Vec<Needed>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Command(String),
    Address(String),
}

/// A variable a found tool wants to be started with.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Needed {
    pub name: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    pub required: bool,
    pub secret: bool,
}

#[derive(Deserialize)]
struct Page {
    servers: Vec<Entry>,
    metadata: Metadata,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Metadata {
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Entry {
    server: Server,
    #[serde(rename = "_meta")]
    meta: Meta,
}

#[derive(Deserialize)]
struct Meta {
    #[serde(rename = "io.modelcontextprotocol.registry/official")]
    official: Official,
}

#[derive(Deserialize)]
struct Official {
    status: String,
}

#[derive(Deserialize)]
struct Server {
    name: String,
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    packages: Vec<Package>,
    #[serde(default)]
    remotes: Vec<Remote>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Package {
    registry_type: String,
    identifier: String,
    version: Option<String>,
    transport: Transport,
    package_arguments: Vec<Input>,
    environment_variables: Vec<Input>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Transport {
    r#type: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Remote {
    r#type: String,
    url: String,
    headers: Vec<Input>,
}

/// An argument, a variable or a header, which the directory describes alike.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Input {
    r#type: String,
    name: String,
    description: Option<String>,
    value: Option<String>,
    default: Option<String>,
    value_hint: Option<String>,
    is_required: bool,
    is_secret: bool,
}

impl Input {
    fn given(&self) -> Option<&String> {
        self.value.as_ref().or(self.default.as_ref())
    }

    fn words(&self) -> Vec<String> {
        let positional = self.r#type == "positional";
        let given = self.given().cloned().or_else(|| {
            let hint = self.value_hint.as_deref().unwrap_or("value");
            (positional || self.is_required).then(|| format!("{{{hint}}}"))
        });
        let name = (!positional).then(|| self.name.clone());
        name.into_iter().chain(given).collect()
    }
}

// The line runs in a shell, and anybody can publish in the directory.
fn harmless(word: &str) -> bool {
    word.chars().all(|c| c.is_ascii_alphanumeric() || "_@/.:=,+~{} -".contains(c))
}

fn local(server: &Server) -> Option<(Way, Vec<Needed>)> {
    let (found, starter) = server.packages.iter().find_map(|p| {
        let starter = match p.registry_type.as_str() {
            "npm" => "npx -y",
            "pypi" => "uvx",
            _ => return None,
        };
        (p.transport.r#type == "stdio").then_some((p, starter))
    })?;
    let mut line = vec![match &found.version {
        Some(version) => format!("{}@{version}", found.identifier),
        None => found.identifier.clone(),
    }];
    line.extend(found.package_arguments.iter().flat_map(Input::words));
    if !line.iter().all(|word| harmless(word)) {
        return None;
    }
    let line: Vec<String> = line.iter().map(|word| quoted(word)).collect();
    let variables = found.environment_variables.iter();
    let asks = variables
        .filter(|v| v.is_required || v.is_secret)
        .map(|v| Needed {
            name: v.name.clone(),
            value: v.given().cloned().unwrap_or_default(),
            hint: v.description.clone(),
            required: v.is_required,
            secret: v.is_secret,
        })
        .collect();
    Some((Way::Command(format!("{starter} {}", line.join(" "))), asks))
}

// The goose sends a key in the Authorization header and fills nothing into addresses.
fn far(server: &Server) -> Option<(Way, Vec<Needed>)> {
    let found = server.remotes.iter().find(|r| {
        r.r#type == "streamable-http"
            && r.url.starts_with("https://")
            && !r.url.contains('{')
            && !r.headers.iter().any(|h| h.is_required && !h.name.eq_ignore_ascii_case("authorization"))
    })?;
    Some((Way::Address(found.url.clone()), Vec::new()))
}

fn title(server: &Server) -> String {
    if let Some(title) = server.title.as_ref().filter(|t| !t.is_empty()) {
        return title.clone();
    }
    let (publisher, own) = server.name.split_once('/').unwrap_or(("", &server.name));
    let name = match own.to_lowercase().as_str() {
        "mcp" | "server" | "mcp-server" => publisher.rsplit('.').next().unwrap_or(own),
        _ => own,
    };
    name.into()
}

// A search finds the text anywhere in the name, so the vendor's own server would drown.
fn rank(id: &str, wanted: &str) -> u8 {
    let id = id.to_lowercase();
    let (publisher, own) = id.split_once('/').unwrap_or(("", &id));
    let vendor = publisher.split('.').nth(1);
    if vendor == Some(wanted) && !publisher.starts_with("io.github.") {
        0
    } else if own == wanted {
        1
    } else if own.contains(wanted) {
        2
    } else {
        3
    }
}

fn usable(entries: &[Entry], wanted: &str) -> Vec<Found> {
    let active = entries.iter().filter(|e| e.meta.official.status == "active");
    let mut found: Vec<Found> = active
        .filter_map(|Entry { server, .. }| {
            let (way, asks) = local(server).or_else(|| far(server))?;
            Some(Found {
                id: server.name.clone(),
                title: title(server),
                best: rank(&server.name, wanted) == 0,
                description: server.description.clone(),
                way,
                asks,
            })
        })
        .collect();
    found.sort_by_key(|f| rank(&f.id, wanted));
    found.truncate(MOST);
    found
}

/// Looks for tools in the public directory, the vendor's own ones first.
pub async fn search(query: &str, host: &Host) -> Result<Vec<Found>, Problem> {
    search_in(DIRECTORY, query, host).await
}

async fn search_in(directory: &str, query: &str, host: &Host) -> Result<Vec<Found>, Problem> {
    // Names in the directory have dashes where people type spaces.
    let words: Vec<&str> = query.split_whitespace().collect();
    let wanted = words.join("-").to_lowercase();
    let mut entries = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..PAGES {
        let mut url = Url::parse(directory)?.join("v0.1/servers")?;
        url.query_pairs_mut()
            .extend_pairs([("search", &*wanted), ("version", "latest"), ("limit", "100")])
            .extend_pairs(cursor.iter().map(|c| ("cursor", c)));
        let reply = match fetch(host.web.get(url)).await {
            Ok(reply) if reply.status == 200 => reply,
            _ => return Err(Problem::no_answer(directory)),
        };
        let page: Page = serde_json::from_str(&reply.text)?;
        entries.extend(page.servers);
        cursor = page.metadata.next_cursor.filter(|c| !c.is_empty());
        if cursor.is_none() {
            break;
        }
    }
    Ok(usable(&entries, &wanted))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use axum::Router;
    use axum::extract::{Query, State};
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    use super::*;
    use crate::tests::{Keys, serve};

    fn entry(name: &str, more: Value) -> Value {
        let mut server = json!({
            "name": name,
            "description": format!("{name} does things"),
            "version": "1.2.0",
        });
        server.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let status = json!({ "status": "active" });
        let meta = json!({ "io.modelcontextprotocol.registry/official": status });
        json!({ "server": server, "_meta": meta })
    }

    fn npm(identifier: &str, more: Value) -> Value {
        let mut package = json!({
            "registryType": "npm",
            "identifier": identifier,
            "version": "1.2.0",
            "transport": { "type": "stdio" },
        });
        package.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({ "packages": [package] })
    }

    fn remote(url: &str, headers: Value) -> Value {
        json!({ "remotes": [{ "type": "streamable-http", "url": url, "headers": headers }] })
    }

    fn find(query: &str, entries: Vec<Value>) -> Vec<Found> {
        let entries: Vec<Entry> = serde_json::from_value(entries.into()).unwrap();
        usable(&entries, query)
    }

    fn ids(found: &[Found]) -> Vec<&str> {
        found.iter().map(|f| f.id.as_str()).collect()
    }

    #[tokio::test]
    async fn the_directory_is_asked_for_the_newest_versions_page_by_page() {
        type Asked = Arc<Mutex<Vec<HashMap<String, String>>>>;
        async fn answer(State(asked): State<Asked>, Query(query): Query<HashMap<String, String>>) -> String {
            let first = !query.contains_key("cursor");
            asked.lock().unwrap().push(query);
            let (name, next) = if first { ("com.a/notes", Some("p1")) } else { ("com.b/notes", None) };
            let servers = [entry(name, npm("a", json!({})))];
            json!({ "servers": servers, "metadata": { "nextCursor": next } }).to_string()
        }
        let asked = Asked::default();
        let app = Router::new().fallback(answer).with_state(asked.clone());
        let host = Host::server(Keys::default());
        let found = search_in(&serve(app).await, "My  notes", &host).await;
        assert_eq!(found.unwrap().len(), 2);
        let asked = asked.lock().unwrap();
        assert_eq!(asked[0]["search"], "my-notes");
        assert_eq!(asked[0]["version"], "latest");
        assert_eq!(asked[1]["cursor"], "p1");
    }

    #[tokio::test]
    async fn a_directory_that_does_not_answer_says_so() {
        let host = Host::server(Keys::default());
        let busy = Router::new().fallback(StatusCode::SERVICE_UNAVAILABLE);
        for address in [serve(busy).await, "http://127.0.0.1:1".into()] {
            let problem = search_in(&address, "notes", &host).await.unwrap_err();
            assert_eq!(problem.id, "noAnswer");
        }
    }

    #[test]
    fn a_package_is_started_with_the_program_its_registry_needs_at_its_version() {
        let arguments = json!([
            { "type": "positional", "value": "serve" },
            { "type": "named", "name": "--mode", "value": "read only" },
        ]);
        let folder = json!([{ "type": "positional", "valueHint": "folder", "isRequired": true }]);
        let pypi = json!({ "packages": [{
            "registryType": "pypi",
            "identifier": "b-notes",
            "version": "2.0",
            "transport": { "type": "stdio" },
            "packageArguments": folder,
        }] });
        let npm = npm("@a/notes", json!({ "packageArguments": arguments }));
        let found = find("notes", vec![entry("com.a/notes", npm), entry("com.b/notes", pypi)]);
        let commands = json!(found.iter().map(|f| &f.way).collect::<Vec<_>>());
        let wanted = json!([
            { "command": "npx -y @a/notes@1.2.0 serve --mode \"read only\"" },
            { "command": "uvx b-notes@2.0 {folder}" },
        ]);
        assert_eq!(commands, wanted);
    }

    #[test]
    fn a_found_tool_asks_for_what_it_needs_and_keeps_quiet_about_the_rest() {
        let variables = json!([
            {
                "name": "URL",
                "isRequired": true,
                "default": "http://localhost",
                "description": "Where it runs",
            },
            { "name": "TOKEN", "isSecret": true },
            { "name": "LOG_LEVEL" },
        ]);
        let npm = npm("a", json!({ "environmentVariables": variables }));
        let found = find("notes", vec![entry("com.a/notes", npm)]);
        let wanted = json!([
            {
                "name": "URL",
                "value": "http://localhost",
                "hint": "Where it runs",
                "required": true,
                "secret": false,
            },
            { "name": "TOKEN", "value": "", "required": false, "secret": true },
        ]);
        assert_eq!(json!(found[0].asks), wanted);
    }

    #[test]
    fn only_what_the_goose_can_use_is_listed() {
        let header = |name: &str| json!([{ "name": name, "isRequired": true }]);
        let mut old = entry("com.f/notes", remote("https://f.example/mcp", json!([])));
        old["_meta"]["io.modelcontextprotocol.registry/official"]["status"] = "deprecated".into();
        let events = json!({ "remotes": [{ "type": "sse", "url": "https://e.example/sse" }] });
        let found = find(
            "notes",
            vec![
                entry("com.a/notes", remote("https://a.example/mcp", json!([]))),
                entry("com.b/notes", remote("https://b.example/mcp", header("Authorization"))),
                entry("com.c/notes", remote("https://c.example/mcp", header("X-Api-Key"))),
                entry("com.d/notes", remote("https://{tenant}.example/mcp", json!([]))),
                entry("com.e/notes", events),
                old,
                entry("com.g/notes", npm("g", json!({ "registryType": "mcpb" }))),
            ],
        );
        assert_eq!(ids(&found), ["com.a/notes", "com.b/notes"]);
        assert_eq!(found[0].way, Way::Address("https://a.example/mcp".into()));
    }

    #[test]
    fn a_command_that_would_do_more_than_start_the_tool_is_not_listed() {
        let lines = ["; rm -rf ~", "$(id)", "& calc", "a\" & calc \"", "> file", "%PATH%", "a\nb"];
        let mut entries: Vec<Value> = lines
            .iter()
            .map(|line| {
                let arguments = json!([{ "type": "positional", "value": line }]);
                entry("com.a/notes", npm("a", json!({ "packageArguments": arguments })))
            })
            .collect();
        entries.push(entry("com.b/notes", remote("http://b.example/mcp", json!([]))));
        assert_eq!(find("notes", entries), []);
    }

    #[test]
    fn the_vendor_itself_comes_first_then_what_carries_the_name() {
        let npm = || npm("x", json!({}));
        let found = find(
            "notion",
            vec![
                entry("ai.shop/best-notion-helper", npm()),
                entry("io.github.notionfan/calendar", npm()),
                entry("io.github.someone/notion", npm()),
                entry("com.notion/mcp", npm()),
            ],
        );
        let wanted = ["com.notion/mcp", "io.github.someone/notion", "ai.shop/best-notion-helper", "io.github.notionfan/calendar"];
        assert_eq!(ids(&found), wanted);
        let best: Vec<bool> = found.iter().map(|f| f.best).collect();
        assert_eq!(best, [true, false, false, false]);
    }

    #[test]
    fn a_tool_that_is_only_called_mcp_goes_by_its_publisher() {
        let npm = |more: Value| npm("a", more);
        let mut titled = npm(json!({}));
        titled["title"] = "My Notes".into();
        let found = find(
            "x",
            vec![
                entry("com.notion/mcp", npm(json!({}))),
                entry("io.github.someone/mcp-server", npm(json!({}))),
                entry("com.c/notes", npm(json!({}))),
                entry("com.d/notes", titled),
            ],
        );
        let titles: Vec<&str> = found.iter().map(|f| f.title.as_str()).collect();
        assert_eq!(titles, ["notion", "someone", "notes", "My Notes"]);
    }
}
