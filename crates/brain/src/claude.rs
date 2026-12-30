use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use serde_json::{Map, Value, json};

use crate::easel;
use crate::errand::Errand;
use crate::host;
use crate::job::{Action, Outcome, Ui, Verdict};
use crate::mcp::{Server, Way};
use crate::painter::{self, BRUSH};
use crate::problem::Problem;
use crate::program::{Env, Program};
use crate::settings::{Leash, Picture};
use crate::system::shell;

// No settings files, because a hook from one could approve an action unseen, and one from the
// work folder would run without a question.
const ARGS: &str = "-p --input-format stream-json --output-format stream-json --include-partial-messages --verbose \
    --permission-mode default --permission-prompt-tool stdio --setting-sources= \
    --disallowedTools AskUserQuestion";

// Keys travel in the environment, and the file next to the work only names them.
fn toolbox(tools: &[Server]) -> (Env, Value) {
    let mut kept = Env::new();
    let mut servers = Map::new();
    for (i, tool) in tools.iter().enumerate() {
        let server = match &tool.way {
            Way::Program { command, args, env } => {
                let mut own = Map::new();
                for (n, (name, value)) in env.iter().enumerate() {
                    let place = format!("GOOSE_TOOL_ENV_{i}_{n}");
                    own.insert(name.clone(), format!("${{{place}}}").into());
                    kept.push((place, value.clone()));
                }
                json!({ "command": command, "args": args, "env": own })
            }
            Way::Address { address, key } => {
                let mut headers = Map::new();
                if !key.is_empty() {
                    let place = format!("GOOSE_TOOL_KEY_{i}");
                    let bearer = format!("Bearer ${{{place}}}");
                    headers.insert("Authorization".into(), bearer.into());
                    kept.push((place, key.clone()));
                }
                json!({ "type": "http", "url": address, "headers": headers })
            }
        };
        servers.insert(tool.name.clone(), server);
    }
    (kept, json!({ "mcpServers": servers }))
}

/// A file in the work folder for one task, which goes when the task is over.
struct Slip {
    name: String,
    path: PathBuf,
}

impl Slip {
    async fn write(dir: &str, ending: &str, text: &str) -> Result<Self, Problem> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let name = format!(".goose-{}-{}.{ending}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
        let path = format!("{dir}/{name}");
        host::write(&path, text).await?;
        Ok(Slip { name, path: path.into() })
    }
}

impl Drop for Slip {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn control(id: &str, request: Value) -> String {
    json!({ "type": "control_request", "request_id": id, "request": request }).to_string()
}

fn reply(agent: &Program, id: &Value, response: Value) {
    let response = json!({ "subtype": "success", "request_id": id, "response": response });
    agent.send(json!({ "type": "control_response", "response": response }).to_string());
}

fn tell(errand: &Errand, ui: &Ui, message: &Value) {
    for c in message["message"]["content"].as_array().into_iter().flatten() {
        match (message["type"].as_str(), c["type"].as_str()) {
            (Some("assistant"), Some("tool_use")) => {
                ui.step(text(&c["id"]), action(errand, &c["name"], &c["input"]));
            }
            (Some("assistant"), Some("text")) => {
                let said = text(&c["text"]).trim();
                if !said.is_empty() {
                    ui.say(said);
                }
            }
            (Some("user"), Some("tool_result")) => {
                let outcome = Outcome { failed: c["is_error"] == true, unasked: false };
                ui.step_done(text(&c["tool_use_id"]), outcome);
            }
            _ => {}
        }
    }
}

// Helpers it sends out write as well, but not to the user.
fn piece(ui: &Ui, message: &Value) {
    if message["parent_tool_use_id"].is_null() {
        let delta = &message["event"]["delta"];
        ui.write(text(&delta["text"]));
        ui.think(text(&delta["thinking"]));
    }
}

fn parse(line: &str) -> Value {
    let message = serde_json::from_str::<Map<_, _>>(line);
    message.map(Value::Object).unwrap_or_default()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// Whether this is our own brush, which asks by itself before it paints.
fn paints(errand: &Errand, name: &Value) -> bool {
    errand.easel.is_some() && text(name) == format!("mcp__{}__{BRUSH}", easel::NAME)
}

fn action(errand: &Errand, name: &Value, input: &Value) -> Action {
    if paints(errand, name) {
        return painter::action(input);
    }
    Action::Tool { tool: text(name).into(), input: input.clone() }
}

fn content(errand: &Errand) -> Value {
    if errand.pictures.is_empty() {
        return errand.prompt.as_str().into();
    }
    let picture = |p: &Picture| json!({ "type": "image", "source": { "type": "base64", "media_type": p.mime, "data": p.data } });
    let words = (!errand.prompt.is_empty()).then(|| json!({ "type": "text", "text": errand.prompt }));
    errand.pictures.iter().map(picture).chain(words).collect()
}

pub async fn work(errand: &Errand, ui: &Ui) -> Result<String, Problem> {
    let dir = &errand.place.dir;
    let command = &errand.brain.command;
    let mut line = format!("{command} {ARGS}");
    let mut slips = Vec::new();
    if errand.hands {
        let about = Slip::write(dir, "md", &errand.place.about).await?;
        line += &format!(" --append-system-prompt-file {}", about.name);
        slips.push(about);
    }
    let (env, file) = toolbox(&errand.tools);
    if !errand.tools.is_empty() {
        let tools = Slip::write(dir, "json", &file.to_string()).await?;
        line += &format!(" --mcp-config {}", tools.name);
        slips.push(tools);
    }

    let mut agent = Program::start(&errand.host, shell(&line, &env), dir, &env)?;
    agent.on_stop(control("stop", json!({ "subtype": "interrupt" })));
    // Reading inside the work folder passes without a question unless a hook asks for one.
    let mut request = json!({ "subtype": "initialize" });
    if errand.ask == Leash::Always {
        let hook = json!({ "matcher": null, "hookCallbackIds": ["ask"] });
        request["hooks"] = json!({ "PreToolUse": [hook] });
    }
    agent.send(control("init", request));
    let prompt = json!({ "role": "user", "content": content(errand) });
    agent.send(json!({ "type": "user", "message": prompt }).to_string());

    let mut heard = false;
    let mut questions = FuturesUnordered::new();
    loop {
        let line = tokio::select! {
            line = agent.next() => line,
            Some((id, input, verdict)) = questions.next() => {
                let answer = match Verdict::refusal(&verdict) {
                    None => json!({ "behavior": "allow", "updatedInput": input }),
                    Some(message) => json!({ "behavior": "deny", "message": message }),
                };
                reply(&agent, &id, answer);
                continue;
            }
        };
        let Some(line) = line else {
            let id = if heard { "ended" } else { "notHere" };
            return Err(Problem::new(id).with("command", command.as_str()));
        };
        heard = true;
        let mut message = parse(&line);
        let request = message["request"].take();
        let id = message["request_id"].take();
        match (message["type"].as_str(), request["subtype"].as_str()) {
            (Some("assistant" | "user"), _) => tell(errand, ui, &message),
            (Some("stream_event"), _) => piece(ui, &message),
            (Some("control_request"), Some("can_use_tool")) if paints(errand, &request["tool_name"]) => {
                reply(&agent, &id, json!({ "behavior": "allow", "updatedInput": request["input"] }));
            }
            (Some("control_request"), Some("can_use_tool")) => {
                let step = text(&request["tool_use_id"]).to_string();
                let action = action(errand, &request["tool_name"], &request["input"]);
                questions.push(async move {
                    let verdict = ui.confirm(step, action).await;
                    (id, request["input"].clone(), verdict)
                });
            }
            (Some("control_request"), Some("hook_callback")) => {
                let ask = json!({ "hookEventName": "PreToolUse", "permissionDecision": "ask" });
                reply(&agent, &id, json!({ "hookSpecificOutput": ask }));
            }
            (Some("result"), _) => {
                agent.done();
                let said = text(&message["result"]);
                return if message["is_error"] == true { Err(Problem::said(said)) } else { Ok(said.into()) };
            }
            _ => {}
        }
    }
}

pub async fn greet(errand: &Errand) -> Result<String, Problem> {
    let command = &errand.brain.command;
    let line = format!("{command} {ARGS}");
    let mut agent = Program::start(&errand.host, shell(&line, &Env::new()), &errand.place.dir, &Env::new())?;
    agent.send(control("init", json!({ "subtype": "initialize" })));
    while let Some(line) = agent.next().await {
        if parse(&line)["type"] == "control_response" {
            return Ok(String::new());
        }
    }
    Err(Problem::new("notHere").with("command", command.as_str()))
}
