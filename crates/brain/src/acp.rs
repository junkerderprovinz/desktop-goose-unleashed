//! The Agent Client Protocol, which most agents speak.

use std::collections::{HashMap, HashSet};
use std::mem;

use futures_util::StreamExt;
use futures_util::future::BoxFuture;
use futures_util::stream::FuturesUnordered;
use serde_json::{Map, Value, json};

use crate::easel;
use crate::errand::Errand;
use crate::job::{Action, Outcome, Ui, Verdict};
use crate::mcp::{Server, Way};
use crate::painter::{self, BRUSH};
use crate::paths::inside;
use crate::problem::Problem;
use crate::program::{Env, Program};
use crate::rpc::{Fault, Message, Rpc};
use crate::settings::Leash;
use crate::system::shell;

const SIGN_IN: i64 = -32000;
const HARMLESS: [&str; 3] = ["read", "search", "think"];
const CHANGES: [&str; 4] = ["edit", "delete", "move", "execute"];

fn older(version: &str, wanted: &str) -> bool {
    let numbers = |v: &str| -> Vec<u32> {
        v.split('.')
            .map(|n| {
                let end = n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len());
                n[..end].parse().unwrap_or(0)
            })
            .collect()
    };
    let (mut version, wanted) = (numbers(version), numbers(wanted));
    version.resize(wanted.len().max(version.len()), 0);
    version[..wanted.len()] < wanted[..]
}

fn servers(tools: &[Server], http: bool) -> Vec<Value> {
    let server = |tool: &Server| match &tool.way {
        Way::Program { command, args, env } => {
            let env: Vec<Value> = env.iter().map(|(name, value)| json!({ "name": name, "value": value })).collect();
            Some(json!({ "name": tool.name, "command": command, "args": args, "env": env }))
        }
        Way::Address { .. } if !http => None,
        Way::Address { address, key } => {
            let mut headers = Vec::new();
            if !key.is_empty() {
                let bearer = format!("Bearer {key}");
                headers.push(json!({ "name": "Authorization", "value": bearer }));
            }
            Some(json!({ "type": "http", "name": tool.name, "url": address, "headers": headers }))
        }
    };
    tools.iter().filter_map(server).collect()
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn string(value: &Value) -> Option<String> {
    value.as_str().filter(|s| !s.is_empty()).map(Into::into)
}

/// A tool call of the agent, put together from its updates.
#[derive(Clone, Default)]
struct Call(Map<String, Value>);

impl Call {
    fn get(&self, name: &str) -> &Value {
        self.0.get(name).unwrap_or(&Value::Null)
    }

    fn kind(&self) -> &str {
        self.get("kind").as_str().unwrap_or_default()
    }

    // Each agent has its own way of telling what it is about to do, and nobody can say yes to a
    // bare "Bash".
    fn action(&self) -> Action {
        let raw = self.get("rawInput");
        let command = match &raw["command"] {
            Value::Array(words) => {
                let words: Vec<&str> = words.iter().filter_map(Value::as_str).collect();
                Some(words.join(" "))
            }
            command => command.as_str().map(Into::into),
        };
        let said = || {
            let said: Vec<&str> =
                list(self.get("content")).filter_map(|c| c["content"]["text"].as_str()).filter(|t| !t.is_empty()).collect();
            said.join("\n")
        };
        let detail = command
            .or_else(|| Some(self.changes()).filter(|s| !s.is_empty()))
            .or_else(|| Some(said()).filter(|s| !s.is_empty()))
            .or_else(|| Some(lines(raw)).filter(|s| !s.is_empty()));
        Action::Other { title: string(self.get("title")).unwrap_or_default(), kind: string(self.get("kind")), detail, path: self.path() }
    }

    /// Whether this is the brush on our easel. Each agent puts the names of the server and the tool together in its
    /// own way, and a command that only mentions them is something else.
    fn paints(&self) -> bool {
        let title = self.get("title").as_str().unwrap_or_default().to_lowercase();
        let Some((before, after)) = title.split_once(BRUSH) else { return false };
        let words: Vec<&str> = [before, after].iter().flat_map(|part| part.split(|c: char| !c.is_alphanumeric())).collect();
        let known = |word: &&str| ["", easel::NAME, "mcp", "server", "tool"].contains(word);
        words.contains(&easel::NAME) && words.iter().all(known) && self.get("rawInput")["command"].is_null()
    }

    fn diffs(&self) -> impl Iterator<Item = &Value> {
        list(self.get("content")).filter(|c| c["type"] == "diff")
    }

    /// What it changes, with the names of the files where there are several.
    fn changes(&self) -> String {
        let several = self.diffs().count() > 1;
        let shown = |diff: &Value| {
            let change = change(diff["oldText"].as_str().unwrap_or_default(), diff["newText"].as_str().unwrap_or_default());
            if several { format!("{}\n{change}", diff["path"].as_str().unwrap_or_default()) } else { change }
        };
        self.diffs().map(shown).collect::<Vec<_>>().join("\n\n")
    }

    fn path(&self) -> Option<String> {
        let raw = self.get("rawInput");
        let first = &self.get("locations")[0];
        self.diffs()
            .find_map(|diff| string(&diff["path"]))
            .or_else(|| string(&first["path"]))
            .or_else(|| string(&raw["path"]))
            .or_else(|| string(&raw["file_path"]))
            .or_else(|| string(&raw["filePath"]))
    }

    /// Whether it only looks at places inside the folder, as far as it says where it looks.
    fn harmless(&self, dir: &str) -> bool {
        let locations = list(self.get("locations")).filter_map(|l| string(&l["path"]));
        let paths: Vec<String> = self.path().into_iter().chain(locations).collect();
        HARMLESS.contains(&self.kind()) && (self.kind() == "think" || !paths.is_empty()) && paths.iter().all(|p| inside(dir, p))
    }
}

/// The lines that go and those that come. Agents may hand over whole files, so what stays at both ends is left out.
fn change(old: &str, new: &str) -> String {
    if old.is_empty() {
        return new.into();
    }
    let (mut old, mut new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    old.drain(..same);
    new.drain(..same);
    let same = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    old.truncate(old.len() - same);
    new.truncate(new.len() - same);
    let old = old.iter().map(|line| format!("- {line}"));
    old.chain(new.iter().map(|line| format!("+ {line}"))).collect::<Vec<_>>().join("\n")
}

fn lines(raw: &Value) -> String {
    let line = |(name, value): (&String, &Value)| match value {
        Value::String(text) => format!("{name}: {text}"),
        value => format!("{name}: {value}"),
    };
    let lines: Vec<String> = raw.as_object().into_iter().flatten().map(line).collect();
    lines.join("\n")
}

struct Decision {
    request: Value,
    call: String,
    options: Value,
    verdict: Verdict,
}

/// A conversation with an agent.
struct Talk<'a> {
    errand: &'a Errand,
    ui: &'a Ui,
    rpc: Rpc,
    /// What the agent said about itself, once it did.
    hello: Value,
    session: Value,
    calls: HashMap<String, Call>,
    allowed: HashSet<String>,
    questions: FuturesUnordered<BoxFuture<'a, Decision>>,
    /// The requests behind them, each with its call.
    open: Vec<(Value, String)>,
    /// What the user wants in place of a step, until the next turn begins with it.
    instead: Option<String>,
    said: String,
    refused: bool,
}

impl<'a> Talk<'a> {
    async fn open(errand: &'a Errand, ui: &'a Ui) -> Result<Self, Problem> {
        let env: Env = errand.agent.env.iter().map(|(name, value)| (name.to_string(), value.to_string())).collect();
        let program = Program::start(&errand.host, shell(&errand.brain.command, &env), &errand.place.dir, &env)?;
        let mut talk = Talk {
            errand,
            ui,
            rpc: Rpc::new(program),
            hello: Value::Null,
            session: Value::Null,
            calls: HashMap::new(),
            allowed: HashSet::new(),
            questions: FuturesUnordered::new(),
            open: Vec::new(),
            instead: None,
            said: String::new(),
            refused: false,
        };
        let client = json!({
            "name": "desktop-goose-unleashed",
            "title": "Desktop Goose Unleashed",
            "version": "1",
        });
        let params = json!({ "protocolVersion": 1, "clientCapabilities": {}, "clientInfo": client });
        let hello = talk.call("initialize", params).await?;
        if let Some(wanted) = errand.agent.at_least
            && older(hello["agentInfo"]["version"].as_str().unwrap_or("0"), wanted)
        {
            return Err(Problem::new("tooOld").with("version", wanted));
        }
        talk.hello = hello;
        Ok(talk)
    }

    fn over(&self) -> Problem {
        let id = if self.hello.is_null() { "notHere" } else { "ended" };
        Problem::new(id).with("command", self.errand.brain.command.as_str())
    }

    /// Calls the agent and takes care of everything it wants before it replies.
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Fault> {
        let id = self.rpc.ask(method, params);
        loop {
            let message = tokio::select! {
                message = self.rpc.next() => message.ok_or_else(|| self.over())?,
                Some(decision) = self.questions.next() => {
                    self.decide(decision);
                    continue;
                }
            };
            match message {
                Message::Reply(reply, result) if reply == id => return result,
                // The only other call puts the agent back on the leash.
                Message::Reply(_, Err(_)) => return Err(self.over().into()),
                Message::Reply(..) => {}
                Message::Note { method, params } if method == "session/update" => {
                    self.update(&params);
                }
                Message::Note { .. } => {}
                Message::Call { id, method, params } if method == "session/request_permission" => {
                    self.ask(id, params);
                }
                Message::Call { id, method, .. } => self.rpc.refuse(id, &method),
            }
        }
    }

    fn update(&mut self, params: &Value) {
        let update = &params["update"];
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            "agent_message_chunk" if update["content"]["type"] == "text" => {
                let piece = update["content"]["text"].as_str().unwrap_or_default();
                self.said += piece;
                self.ui.write(piece);
            }
            "agent_thought_chunk" => self.ui.think(update["content"]["text"].as_str().unwrap_or_default()),
            "tool_call" | "tool_call_update" => {
                self.track(update);
            }
            "current_mode_update" => {
                if let Some(mode) = self.errand.agent.mode
                    && update["currentModeId"] != mode
                {
                    let params = json!({ "sessionId": params["sessionId"], "modeId": mode });
                    self.rpc.ask("session/set_mode", params);
                }
            }
            _ => {}
        }
    }

    /// Whether it is about to use our brush, which asks by itself before it paints.
    fn paints(&self, call: &Call) -> bool {
        self.errand.easel.is_some() && call.paints()
    }

    fn action(&self, call: &Call) -> Action {
        if !self.paints(call) {
            return call.action();
        }
        let raw = call.get("rawInput");
        painter::action(if raw["arguments"].is_object() { &raw["arguments"] } else { raw })
    }

    /// Hands on what it said so far as a text of its own.
    fn speak(&mut self) {
        if !self.said.trim().is_empty() {
            self.ui.say(self.said.trim());
        }
        self.said.clear();
    }

    fn track(&mut self, update: &Value) -> (String, Call) {
        let id = update["toolCallId"].as_str().unwrap_or_default().to_string();
        let known = self.calls.get(&id).cloned();
        let mut call = known.clone().unwrap_or_default();
        for (name, value) in update.as_object().into_iter().flatten() {
            if !value.is_null() && name != "sessionUpdate" {
                call.0.insert(name.clone(), value.clone());
            }
        }
        self.calls.insert(id.clone(), call.clone());
        if known.is_none() {
            self.speak();
            self.ui.step(&id, self.action(&call));
        }
        let status = call.get("status");
        let done = status == "completed";
        if (done || status == "failed") && known.is_none_or(|k| k.get("status") != status) {
            let asked = self.errand.ask == Leash::Never || self.allowed.contains(&id) || self.paints(&call);
            let unasked = done && CHANGES.contains(&call.kind()) && !asked;
            let failed = !done;
            self.ui.step_done(&id, Outcome { failed, unasked });
        }
        (id, call)
    }

    fn ask(&mut self, request: Value, mut params: Value) {
        let (id, call) = self.track(&params["toolCall"]);
        if self.instead.is_some() {
            return self.withdraw(request, &id);
        }
        let mut decision = Decision { request, call: id.clone(), options: params["options"].take(), verdict: Verdict::Yes };
        let harmless = self.errand.ask == Leash::Changes && call.harmless(&self.errand.place.dir);
        if harmless || self.paints(&call) {
            return self.decide(decision);
        }
        self.open.push((decision.request.clone(), id.clone()));
        let (ui, action) = (self.ui, self.action(&call));
        self.questions.push(Box::pin(async move {
            decision.verdict = ui.confirm(id, action).await;
            decision
        }));
    }

    fn decide(&mut self, decision: Decision) {
        // With "always" the agent would stop asking, so that answer is only the last resort for
        // a yes.
        let ok = decision.verdict == Verdict::Yes;
        let kinds = if ok { ["allow_once", "allow_always"] } else { ["reject_once", "reject_always"] };
        self.refused = decision.verdict == Verdict::No;
        self.open.retain(|(request, _)| *request != decision.request);
        if ok {
            self.allowed.insert(decision.call);
        }
        let option = kinds.iter().find_map(|kind| list(&decision.options).find(|o| o["kind"] == *kind));
        let outcome = match option {
            Some(option) => json!({ "outcome": "selected", "optionId": option["optionId"] }),
            None => json!({ "outcome": "cancelled" }),
        };
        let answer = json!({ "outcome": outcome });
        self.rpc.answer(decision.request, answer);
        if let Verdict::Instead(text) = decision.verdict {
            self.end_turn(text);
        }
    }

    /// Has the agent stop where it is, because it only listens again once its turn is over.
    fn end_turn(&mut self, instead: String) {
        self.instead = Some(instead);
        self.questions.clear();
        for (request, call) in mem::take(&mut self.open) {
            self.withdraw(request, &call);
        }
        self.rpc.note("session/cancel", json!({ "sessionId": self.session["sessionId"] }));
    }

    fn withdraw(&self, request: Value, call: &str) {
        self.rpc.answer(request, json!({ "outcome": { "outcome": "cancelled" } }));
        self.ui.step_done(call, Outcome { failed: true, unasked: false });
    }

    // Some agents list their modes as such, others as one of their options.
    async fn enter(&mut self, mode: &str) -> Result<(), Fault> {
        let session = self.session["sessionId"].clone();
        let modes = &self.session["modes"];
        if list(&modes["availableModes"]).any(|m| m["id"] == mode) {
            if modes["currentModeId"] != mode {
                let params = json!({ "sessionId": session, "modeId": mode });
                self.call("session/set_mode", params).await?;
            }
            return Ok(());
        }
        let option = list(&self.session["configOptions"])
            .find(|o| (o["category"] == "mode" || o["id"] == "mode") && offers(o, mode))
            .ok_or_else(|| Problem::new("noLeash"))?;
        if option["currentValue"] != mode {
            let params = json!({ "sessionId": session, "configId": option["id"], "value": mode });
            self.call("session/set_config_option", params).await?;
        }
        Ok(())
    }

    async fn run(&mut self) -> Result<String, Fault> {
        let Errand { agent, tools, place, prompt, pictures, .. } = self.errand;
        let abilities = &self.hello["agentCapabilities"];
        if !pictures.is_empty() && abilities["promptCapabilities"]["image"] != true {
            return Err(Problem::new("noPictures").into());
        }
        let tools = if agent.tools { servers(tools, abilities["mcpCapabilities"]["http"] == true) } else { Vec::new() };
        let params = json!({ "cwd": place.dir, "mcpServers": tools });
        self.session = self.call("session/new", params).await?;
        self.rpc.note_on_stop("session/cancel", json!({ "sessionId": self.session["sessionId"] }));
        if let Some(mode) = agent.mode {
            self.enter(mode).await?;
        }
        let words = |text: &str| json!({ "type": "text", "text": text });
        let about = self.errand.hands.then(|| words(&place.about));
        let shown = pictures.iter().map(|p| json!({ "type": "image", "mimeType": p.mime, "data": p.data }));
        let asked = (!prompt.is_empty()).then(|| words(prompt));
        let mut told: Vec<Value> = about.into_iter().chain(shown).chain(asked).collect();
        loop {
            let params = json!({ "sessionId": self.session["sessionId"], "prompt": told });
            let end = self.call("session/prompt", params).await;
            let Some(text) = self.instead.take() else {
                let said = self.said.trim();
                if end?["stopReason"] != "end_turn" && !self.refused && said.is_empty() {
                    return Err(Problem::new("ended").into());
                }
                return Ok(said.into());
            };
            // Some agents report a turn that was cancelled as an error.
            if let Err(broken @ Fault::Broken(_)) = end {
                return Err(broken);
            }
            self.speak();
            told = vec![words(&text)];
        }
    }
}

fn offers(option: &Value, mode: &str) -> bool {
    list(&option["options"]).any(|o| match &o["options"] {
        Value::Array(group) => group.iter().any(|o| o["value"] == mode),
        _ => o["value"] == mode,
    })
}

pub async fn work(errand: &Errand, ui: &Ui) -> Result<String, Problem> {
    let mut talk = Talk::open(errand, ui).await?;
    let how = talk.run().await;
    talk.rpc.done();
    match how {
        Err(Fault::Refused { code: SIGN_IN, .. }) => Err(Problem::new("signIn")),
        result => Ok(result?),
    }
}

/// Returns the name and the version of the agent.
pub async fn greet(errand: &Errand) -> Result<String, Problem> {
    let nobody = Ui::nobody();
    let talk = Talk::open(errand, &nobody).await?;
    let agent = &talk.hello["agentInfo"];
    let name = string(&agent["title"]).or(string(&agent["name"]));
    let words: Vec<String> = name.into_iter().chain(string(&agent["version"])).collect();
    Ok(words.join(" "))
}
