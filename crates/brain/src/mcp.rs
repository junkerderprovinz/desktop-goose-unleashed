use reqwest::Response;
use reqwest::header::LOCATION;
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::calendar::REDIRECTS;
use crate::host::{Host, whole};
use crate::problem::Problem;
use crate::program::{Env, Program};
use crate::rpc::{Fault, Rpc};
use crate::stream::{self, Lines};
use crate::system::program;

pub const VERSION: &str = "2025-06-18";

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
            .map(|c| {
                let said = [&c["text"], &c["resource"]["text"], &c["uri"]].into_iter().find_map(Value::as_str);
                said.map_or_else(|| format!("[{}]", c["type"].as_str().unwrap_or_default()), Into::into)
            })
            .collect();
        let picture = content.iter().rfind(|c| c["type"] == "image");
        let picture = picture.and_then(|c| Some(format!("data:{};base64,{}", c["mimeType"].as_str()?, c["data"].as_str()?)));
        Ok(Answer { text: said.join("\n"), picture, failed: answer["isError"] == true })
    }

    /// The task is over, and what the tools opened for the user may stay.
    pub fn done(&mut self) {
        if let Link::Pipe(rpc) = &mut self.link {
            rpc.done();
        }
    }
}

enum Link {
    Pipe(Rpc),
    Http(Http),
}

struct Http {
    host: Host,
    address: Url,
    key: String,
    session: Option<String>,
    calls: u64,
}

impl Link {
    fn open(way: &Way, host: &Host, dir: &str) -> Result<Self, Problem> {
        Ok(match way {
            Way::Program { command, args, env } => Link::Pipe(Rpc::new(Program::start(host, program(command, args, env), dir, env)?)),
            Way::Address { address, key } => {
                Link::Http(Http { host: host.clone(), address: Url::parse(address)?, key: key.clone(), session: None, calls: 0 })
            }
        })
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Problem> {
        match self {
            Link::Pipe(rpc) => match rpc.call(method, params).await {
                Some(result) => Ok(result?),
                None => Err(Problem::said("stopped")),
            },
            Link::Http(http) => http.call(method, params).await,
        }
    }

    async fn note(&mut self, method: &str) -> Result<(), Problem> {
        match self {
            Link::Pipe(rpc) => rpc.note(method, json!({})),
            Link::Http(http) => {
                let note = json!({ "jsonrpc": "2.0", "method": method });
                http.post(note).await?;
            }
        }
        Ok(())
    }
}

impl Http {
    async fn post(&mut self, message: Value) -> Result<Response, Problem> {
        for _ in 0..=REDIRECTS {
            let mut request = self.host.web.post(self.address.clone()).json(&message);
            request = request.header("accept", "application/json, text/event-stream").header("mcp-protocol-version", VERSION);
            if !self.key.is_empty() {
                request = request.bearer_auth(&self.key);
            }
            if let Some(session) = &self.session {
                request = request.header("mcp-session-id", session);
            }
            // The address can hold a key, and what is said here goes to the model.
            let reply = request.send().await.map_err(|e| Problem::said(e.without_url()))?;
            let status = reply.status().as_u16();
            match status {
                307 | 308 => {
                    let next = reply.headers().get(LOCATION).and_then(|to| self.address.join(to.to_str().ok()?).ok());
                    self.address = next.filter(|to| to.origin() == self.address.origin()).ok_or_else(|| Problem::said(status))?;
                    continue;
                }
                401 | 403 => return Err(Problem::new("badKey")),
                300.. => return Err(Problem::said(status)),
                _ => {}
            }
            if self.session.is_none() {
                let session = reply.headers().get("mcp-session-id");
                self.session = session.and_then(|s| s.to_str().ok()).map(Into::into);
            }
            return Ok(reply);
        }
        Err(Problem::said("too many redirects"))
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Problem> {
        self.calls += 1;
        let id = self.calls;
        let call = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        let mut answer = answer(self.post(call).await?, id).await?;
        match answer["error"].take() {
            Value::Null => Ok(answer["result"].take()),
            error => Err(Fault::refused(&error).into()),
        }
    }
}

/// The message with this id. It comes as plain JSON or in a stream of events, which a server may leave open.
async fn answer(reply: Response, id: u64) -> Result<Value, Problem> {
    let find = |text: &str| -> Result<Option<Value>, Problem> {
        let messages = match serde_json::from_str(text)? {
            Value::Array(batch) => batch,
            message => vec![message],
        };
        Ok(messages.into_iter().find(|m| m["id"] == id))
    };
    if !stream::is_one(&reply) {
        let text = whole(reply).await.map_err(|e| Problem::said(e.without_url()))?.text;
        return Ok(find(&text)?.unwrap_or_default());
    }
    let mut lines = Lines::of(reply);
    let mut event = String::new();
    while let Some(line) = lines.next().await.map_err(|e| Problem::said(e.without_url()))? {
        if let Some(data) = line.strip_prefix("data:") {
            event += data.trim();
            event.push('\n');
        } else if line.is_empty()
            && !event.trim().is_empty()
            && let Some(answer) = find(&std::mem::take(&mut event))?
        {
            return Ok(answer);
        }
    }
    Ok(Value::Null)
}
