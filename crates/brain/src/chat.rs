//! Models behind the OpenAI chat API, with a few tools of our own.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Value, json};

use crate::catalog::cloud;
use crate::errand::Errand;
use crate::host::{self, Host, fetch};
use crate::job::{Action, Outcome, Ui};
use crate::mcp::{self, Answer, Toolbox};
use crate::paths::{inside, resolve};
use crate::problem::Problem;
use crate::program::run;
use crate::settings::{Brain, Leash};

const ROUNDS: usize = 50;
/// What one tool may add to the conversation before it is cut.
const LONGEST: usize = 40_000;

const FILE: &str = "The file, relative to the work folder or absolute.";

fn tool(name: &str, description: &str, properties: &[(&str, &str)]) -> Value {
    let names: Vec<&str> = properties.iter().map(|(name, _)| *name).collect();
    let mut described = json!({});
    for (name, description) in properties {
        described[*name] = json!({ "type": "string", "description": description });
    }
    let parameters = json!({ "type": "object", "properties": described, "required": names });
    offer(name, Some(description), &parameters)
}

fn offer(name: &str, description: Option<&str>, parameters: &Value) -> Value {
    let mut function = json!({ "name": name, "parameters": parameters });
    if let Some(description) = description {
        function["description"] = description.into();
    }
    json!({ "type": "function", "function": function })
}

fn hands() -> Vec<Value> {
    vec![
        tool("list_files", "List the files in a folder.", &[("path", "The folder, relative to the work folder or absolute.")]),
        tool("read_file", "Read a text file.", &[("path", FILE)]),
        tool(
            "write_file",
            "Write a text file and replace what it held.",
            &[("path", FILE), ("content", "Everything the file shall hold.")],
        ),
        tool(
            "run_command",
            "Run a command in the shell of this system, in the work folder, and return what it prints.",
            &[("command", "The command.")],
        ),
    ]
}

fn base(brain: &Brain) -> &str {
    cloud(&brain.client).unwrap_or(&brain.address).trim_end_matches('/')
}

async fn ask(brain: &Brain, host: &Host, path: &str, body: Option<&Value>) -> Result<Value, Problem> {
    let url = format!("{}{path}", base(brain));
    let mut request = match body {
        Some(body) => host.web.post(url).json(body),
        None => host.web.get(url),
    };
    if !brain.key.is_empty() {
        request = request.bearer_auth(&brain.key);
        if brain.client == "anthropic" {
            request = request.header("x-api-key", &brain.key).header("anthropic-version", "2023-06-01");
        }
    }
    let nobody = || Problem::no_answer(base(brain));
    let reply = fetch(request).await.map_err(|_| nobody())?;
    match reply.status {
        300..400 => Err(nobody()),
        401 | 403 => Err(Problem::new("badKey")),
        400.. => {
            let said: String = complaint(&reply.text).chars().take(500).collect();
            Err(Problem::said(said).with("status", reply.status))
        }
        _ => Ok(serde_json::from_str(&reply.text)?),
    }
}

// Not every server puts its errors into JSON, and some put them into a list.
fn complaint(text: &str) -> String {
    let said: Value = serde_json::from_str(text).unwrap_or_default();
    let said = said.get(0).unwrap_or(&said);
    let words = [&said["error"]["message"], &said["message"], &said["error"]];
    let found = words.into_iter().find_map(Value::as_str);
    found.unwrap_or(text).into()
}

/// The models a key can talk to.
pub async fn models(brain: &Brain, host: &Host) -> Result<Vec<String>, Problem> {
    let brain = Brain { key: host.key(&brain.id, &brain.key).await?, ..brain.clone() };
    match talkers(&brain, host).await {
        Err(problem) if has_no_list(&problem) => Ok(Vec::new()),
        found => found,
    }
}

async fn talkers(brain: &Brain, host: &Host) -> Result<Vec<String>, Problem> {
    // These sit in the same lists but hold no conversation.
    static MUTE: LazyLock<Regex> = LazyLock::new(|| {
        let kinds = "embed|rerank|whisper|tts|transcri|speech|moderation|dall-e|image|veo|sora";
        Regex::new(&format!("(?i){kinds}")).unwrap()
    });
    let list = ask(brain, host, "/models", None).await?;
    let ids = list["data"].as_array().into_iter().flatten();
    Ok(ids
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.strip_prefix("models/").unwrap_or(id))
        .filter(|id| !MUTE.is_match(id))
        .map(Into::into)
        .collect())
}

/// Whether a service answered but does not tell its models, which not every one does.
fn has_no_list(problem: &Problem) -> bool {
    matches!(status(problem), Some(404 | 405))
}

async fn model(brain: &Brain, host: &Host) -> Result<Option<String>, Problem> {
    if brain.model.is_empty() { Ok(talkers(brain, host).await?.into_iter().next()) } else { Ok(Some(brain.model.clone())) }
}

/// Returns the name of the model that would answer.
pub async fn greet(errand: &Errand) -> Result<String, Problem> {
    let Errand { brain, host, .. } = errand;
    if brain.client == "openrouter" {
        // It shows its models to everybody, so the list says nothing about the key.
        ask(brain, host, "/key", None).await?;
    }
    let found = talkers(brain, host).await;
    if brain.model.is_empty() {
        return Ok(found?.into_iter().next().unwrap_or_default());
    }
    match found {
        Err(problem) if !has_no_list(&problem) => Err(problem),
        _ => Ok(brain.model.clone()),
    }
}

/// The tools a model can use: files, commands and whatever the tool servers bring.
struct Hands<'a> {
    errand: &'a Errand,
    boxes: Vec<Toolbox>,
    /// By the name the model knows a tool by: its box, its own name and its title.
    foreign: HashMap<String, (usize, String, String)>,
    offered: Vec<Value>,
}

impl<'a> Hands<'a> {
    async fn open(errand: &'a Errand) -> Result<Self, Problem> {
        let offered = if errand.hands { hands() } else { Vec::new() };
        let mut own = Hands { errand, boxes: Vec::new(), foreign: HashMap::new(), offered };
        for server in &errand.tools {
            let open = match mcp::connect(server, &errand.host, &errand.place.dir).await {
                Ok(open) => open,
                // Nobody added this one, so a task that never needed it goes on.
                Err(_) if errand.host.sight.as_ref().is_some_and(|sight| sight.name == server.name) => continue,
                Err(_) => return Err(Problem::new("toolGone").with("name", server.name.as_str())),
            };
            for tool in &open.tools {
                let simple = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
                let id: String =
                    format!("{}__{}", server.name, tool.name).chars().map(|c| if simple(c) { c } else { '_' }).take(64).collect();
                let description = tool.description.as_deref();
                own.offered.push(offer(&id, description, &tool.input_schema));
                let title = format!("{}: {}", server.name, tool.name);
                let place = (own.boxes.len(), tool.name.clone(), title);
                own.foreign.insert(id, place);
            }
            own.boxes.push(open);
        }
        Ok(own)
    }

    /// How the page names a call, in the terms it uses for the agents.
    fn shown(&self, name: &str, input: &Value) -> Action {
        let (tool, input) = match name {
            "list_files" => ("Glob", json!({ "path": input["path"] })),
            "read_file" => ("Read", json!({ "path": input["path"] })),
            "write_file" => {
                let shown = json!({ "path": input["path"], "content": input["content"] });
                ("Write", shown)
            }
            "run_command" => ("Bash", json!({ "command": input["command"] })),
            _ => {
                let foreign = self.foreign.get(name);
                return Action::Other {
                    title: foreign.map_or(name, |(.., title)| title).into(),
                    kind: None,
                    detail: Some(pretty(input)),
                    path: None,
                };
            }
        };
        Action::Tool { tool: tool.into(), input }
    }

    /// Does what the model wants, after a question where one is due.
    async fn act(&mut self, step: &str, function: &Value, ui: &Ui) -> Result<Answer, Problem> {
        let name = function["name"].as_str().unwrap_or_default();
        let arguments = function["arguments"].as_str().filter(|a| !a.is_empty());
        let input: Value = serde_json::from_str(arguments.unwrap_or("{}"))?;
        let shown = self.shown(name, &input);
        ui.step(step, shown.clone());
        let place = &self.errand.place;
        let looking = matches!(name, "list_files" | "read_file") && input["path"].as_str().is_some_and(|p| inside(&place.dir, p));
        let passes = looking && self.errand.ask == Leash::Changes;
        if !passes && !ui.confirm(step.into(), shown).await {
            let no = "The user declined this action. Do not try it another way.";
            return Ok(Answer { text: no.into(), failed: true, ..Answer::default() });
        }
        self.reach(name, &input).await
    }

    async fn reach(&mut self, name: &str, input: &Value) -> Result<Answer, Problem> {
        if let Some((at, own, _)) = self.foreign.get(name) {
            return self.boxes[*at].call(own, input).await;
        }
        let given = |name: &str| {
            let missing = || Problem::said(format!("The argument {name} is missing."));
            input[name].as_str().ok_or_else(missing)
        };
        let dir = &self.errand.place.dir;
        let text = match name {
            "list_files" => host::list(&resolve(dir, given("path")?)).await?.join("\n"),
            "read_file" => host::read(&resolve(dir, given("path")?)).await?,
            "write_file" => {
                host::write(&resolve(dir, given("path")?), given("content")?).await?;
                "Written.".into()
            }
            "run_command" => {
                let (printed, status) = run(&self.errand.host, given("command")?, dir).await?;
                let code = status.code().map_or("null".into(), |c| c.to_string());
                let text = format!("{printed}\n[exit code {code}]");
                return Ok(Answer { text, failed: !status.success(), ..Answer::default() });
            }
            _ => return Err(Problem::said(format!("There is no tool called {name}."))),
        };
        Ok(Answer { text, ..Answer::default() })
    }
}

fn pretty(input: &Value) -> String {
    let mut out = Vec::new();
    let mut writer = Serializer::with_formatter(&mut out, PrettyFormatter::with_indent(b" "));
    input.serialize(&mut writer).expect("a value is JSON");
    String::from_utf8_lossy(&out).into_owned()
}

fn status(problem: &Problem) -> Option<u64> {
    problem.params.get("status").and_then(Value::as_u64)
}

/// Whether a server turned the tools down, which a small local model may not know at all.
fn knows_no_tools(problem: &Problem) -> bool {
    static TOOLS: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)tool|function").unwrap());
    status(problem).is_some_and(|s| s < 500) && TOOLS.is_match(problem.text())
}

/// Whether a server complains that its model has no eyes.
fn sees_nothing(problem: &Problem) -> bool {
    // Some servers only miss a string where the list with the pictures is.
    static EYES: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("(?i)image|picture|vision|visual|modal|content.*string|string.*content|sequence").unwrap());
    status(problem).is_some() && EYES.is_match(problem.text())
}

fn image(url: &str) -> Value {
    json!({ "type": "image_url", "image_url": { "url": url } })
}

fn question(errand: &Errand) -> Value {
    if errand.pictures.is_empty() {
        return errand.prompt.as_str().into();
    }
    let words = (!errand.prompt.is_empty()).then(|| json!({ "type": "text", "text": errand.prompt }));
    errand.pictures.iter().map(|picture| image(&picture.url())).chain(words).collect()
}

const FOUND: &str = "The picture the tool returned:";

/// Whether this is the message with the picture of a tool.
fn shows_picture(message: &Value) -> bool {
    message["role"] == "user" && message["content"][0]["text"] == FOUND
}

pub async fn work(errand: &Errand, ui: &Ui) -> Result<String, Problem> {
    let Errand { brain, host, .. } = errand;
    let model = model(brain, host).await?;
    let mut hands = Hands::open(errand).await?;
    let mut talk = json!({ "model": model, "messages": [{ "role": "user", "content": question(errand) }] });
    if errand.hands {
        talk["messages"].as_array_mut().unwrap().insert(0, json!({ "role": "system", "content": errand.place.about }));
        talk["tools"] = json!(hands.offered);
    }
    if errand.hands && brain.client == "miniassistant" {
        // Without a word it forgets what it is told over this API.
        talk["persist_memory"] = true.into();
    }

    let mut sees = true;
    for round in 0..ROUNDS {
        let mut answer = ask(brain, host, "/chat/completions", Some(&talk)).await;
        if round == 0 && answer.as_ref().is_err_and(knows_no_tools) {
            talk.as_object_mut().unwrap().remove("tools");
            answer = ask(brain, host, "/chat/completions", Some(&talk)).await;
        }
        if round == 0 && !errand.pictures.is_empty() && answer.as_ref().is_err_and(sees_nothing) {
            return Err(Problem::new("noPictures"));
        }
        // Servers have no common word for a model without eyes, so any complaint about a new picture counts.
        let turned_down = answer.as_ref().is_err_and(|p| p.params.contains_key("status"));
        let messages = talk["messages"].as_array_mut().unwrap();
        if turned_down && messages.pop_if(|last| shows_picture(last)).is_some() {
            sees = false;
            answer = ask(brain, host, "/chat/completions", Some(&talk)).await;
        }
        let mut answer = answer?;
        let message = answer.pointer_mut("/choices/0/message").map(Value::take);
        let message = message.ok_or_else(|| Problem::said("The model gave no answer."))?;
        let calls = message["tool_calls"].as_array().cloned();
        let said = message["content"].as_str().unwrap_or_default().trim();
        let Some(calls) = calls.filter(|c| !c.is_empty()) else {
            return Ok(said.into());
        };
        if !said.is_empty() {
            ui.say(said);
        }
        let mut news = vec![message.clone()];
        let mut picture = None;
        for (i, call) in calls.iter().enumerate() {
            let step = match call["id"].as_str() {
                None | Some("") => format!("{round}-{i}"),
                Some(id) => id.into(),
            };
            let result = hands.act(&step, &call["function"], ui).await;
            let result = result.unwrap_or_else(|p| Answer { text: p.text().into(), failed: true, ..Answer::default() });
            ui.step_done(&step, Outcome { failed: result.failed, unasked: false });
            picture = result.picture.or(picture);
            let text: String = result.text.chars().take(LONGEST).collect();
            news.push(json!({ "role": "tool", "tool_call_id": call["id"], "content": text }));
        }
        let messages = talk["messages"].as_array_mut().unwrap();
        messages.extend(news);
        if let Some(url) = picture.filter(|_| sees) {
            messages.retain(|m| !shows_picture(m));
            let words = json!({ "type": "text", "text": FOUND });
            messages.push(json!({ "role": "user", "content": [words, image(&url)] }));
        }
    }
    Err(Problem::new("tooLong"))
}
