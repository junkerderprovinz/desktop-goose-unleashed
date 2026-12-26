use reqwest::header::CONTENT_TYPE;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::host::{Host, Reply, fetch};
use crate::paths::quoted;
use crate::problem::Problem;
use crate::program::{Env, Program};
use crate::rpc::{Fault, Rpc};

const VERSION: &str = "2025-06-18";

/// A tool server, ready to be handed to an agent or opened with [`connect`].
#[derive(Clone)]
pub struct Server {
    pub name: String,
    pub way: Way,
}

#[derive(Clone)]
pub enum Way {
    Program { command: String, args: Vec<String>, env: Env },
    Address { address: String, key: String },
}

/// An open tool server. Dropping it ends its program.
pub struct Toolbox {
    link: Link,
    pub tools: Vec<Offer>,
}

/// What came of using a tool.
#[derive(Default)]
pub struct Answer {
    pub text: String,
    /// The address of a picture that came along, which holds the picture itself.
    pub picture: Option<String>,
    pub failed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub input_schema: Value,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Page {
    tools: Vec<Offer>,
    next_cursor: Option<String>,
}

pub async fn connect(server: &Server, host: &Host, dir: &str) -> Result<Toolbox, Problem> {
    let mut link = Link::open(&server.way, host, dir)?;
    let client = json!({ "name": "desktop-goose-unleashed", "version": "1" });
    let hello = json!({ "protocolVersion": VERSION, "capabilities": {}, "clientInfo": client });
    link.call("initialize", hello).await?;
    link.note("notifications/initialized").await?;
    let mut tools = Vec::new();
    let mut params = json!({});
    loop {
        let page: Page = serde_json::from_value(link.call("tools/list", params).await?)?;
        tools.extend(page.tools);
        let Some(cursor) = page.next_cursor.filter(|c| !c.is_empty()) else {
            return Ok(Toolbox { link, tools });
        };
        params = json!({ "cursor": cursor });
    }
}

impl Toolbox {
    pub async fn call(&mut self, name: &str, input: &Value) -> Result<Answer, Problem> {
        let params = json!({ "name": name, "arguments": input });
        let answer = self.link.call("tools/call", params).await?;
        let content = answer["content"].as_array().map_or(&[][..], Vec::as_slice);
        let said: Vec<String> = content
            .iter()
            .map(|c| match c["text"].as_str() {
                Some(text) => text.into(),
                None => format!("[{}]", c["type"].as_str().unwrap_or_default()),
            })
            .collect();
        let picture = content.iter().rfind(|c| c["type"] == "image");
        let picture = picture.and_then(|c| Some(format!("data:{};base64,{}", c["mimeType"].as_str()?, c["data"].as_str()?)));
        Ok(Answer { text: said.join("\n"), picture, failed: answer["isError"] == true })
    }
}

enum Link {
    Pipe { rpc: Rpc, line: String },
    Http(Http),
}

struct Http {
    host: Host,
    address: String,
    key: String,
    session: Option<String>,
    calls: u64,
}

impl Link {
    fn open(way: &Way, host: &Host, dir: &str) -> Result<Self, Problem> {
        match way {
            Way::Program { command, args, env } => {
                let mut line = quoted(command);
                for arg in args {
                    line = format!("{line} {}", quoted(arg));
                }
                let rpc = Rpc::new(Program::start(host, &line, dir, env)?);
                Ok(Link::Pipe { rpc, line })
            }
            Way::Address { address, key } => {
                Ok(Link::Http(Http { host: host.clone(), address: address.clone(), key: key.clone(), session: None, calls: 0 }))
            }
        }
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Problem> {
        match self {
            Link::Pipe { rpc, line } => match rpc.call(method, params).await {
                Some(result) => Ok(result?),
                None => Err(Problem::said(format!("{line} stopped"))),
            },
            Link::Http(http) => http.call(method, params).await,
        }
    }

    async fn note(&mut self, method: &str) -> Result<(), Problem> {
        match self {
            Link::Pipe { rpc, .. } => rpc.note(method),
            Link::Http(http) => {
                let note = json!({ "jsonrpc": "2.0", "method": method });
                http.post(note).await?;
            }
        }
        Ok(())
    }
}

impl Http {
    async fn post(&mut self, message: Value) -> Result<Reply, Problem> {
        let mut request = self.host.web.post(&self.address).json(&message);
        request = request.header("accept", "application/json, text/event-stream").header("mcp-protocol-version", VERSION);
        if !self.key.is_empty() {
            request = request.bearer_auth(&self.key);
        }
        if let Some(session) = &self.session {
            request = request.header("mcp-session-id", session);
        }
        let reply = fetch(request).await.map_err(Problem::said)?;
        match reply.status {
            401 | 403 => return Err(Problem::new("badKey")),
            400.. => return Err(Problem::said(format!("{}: {}", self.address, reply.status))),
            _ => {}
        }
        if self.session.is_none() {
            let session = reply.headers.get("mcp-session-id");
            self.session = session.and_then(|s| s.to_str().ok()).map(Into::into);
        }
        Ok(reply)
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Problem> {
        self.calls += 1;
        let id = self.calls;
        let call = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let reply = self.post(call).await?;
        let mut messages = messages(&reply)?.into_iter();
        let mut answer = messages.find(|m| m["id"] == id).unwrap_or_default();
        match answer["error"].take() {
            Value::Null => Ok(answer["result"].take()),
            error => Err(Fault::refused(&error).into()),
        }
    }
}

// The answer to a POST is either plain JSON or a stream of events that carries it.
fn messages(reply: &Reply) -> Result<Vec<Value>, Problem> {
    let kind = reply.headers.get(CONTENT_TYPE);
    let streams = kind.is_some_and(|k| k.to_str().is_ok_and(|k| k.contains("text/event-stream")));
    let text = reply.text.replace("\r\n", "\n");
    let parts: Vec<String> = if streams {
        let data = |event: &str| {
            let lines = event.lines().filter_map(|l| l.strip_prefix("data:"));
            lines.map(str::trim).collect::<Vec<_>>().join("\n")
        };
        text.split("\n\n").map(data).collect()
    } else {
        vec![text]
    };
    let mut messages = Vec::new();
    for part in parts.iter().filter(|p| !p.is_empty()) {
        match serde_json::from_str(part)? {
            Value::Array(batch) => messages.extend(batch),
            message => messages.push(message),
        }
    }
    Ok(messages)
}
