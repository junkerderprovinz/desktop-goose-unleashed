//! Models behind the OpenAI chat API, with a few tools of our own.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::LazyLock;

use regex::Regex;
use reqwest::Response;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Value, json};
use tokio::time::timeout;

use crate::catalog::cloud;
use crate::errand::{Errand, PATIENCE};
use crate::host::{self, Host, Reply, whole};
use crate::job::{Action, Outcome, Ui, Verdict};
use crate::mcp::{self, Answer, Toolbox};
use crate::painter::{self, BRUSH, PURPOSE};
use crate::paths::{inside, resolve};
use crate::problem::Problem;
use crate::program::run;
use crate::settings::{Brain, Leash, Round};
use crate::stream::{self, Message};

const ROUNDS: usize = 50;
/// What one tool may add to the conversation before it is cut. Behind an address of the user there is mostly a small
/// model on a machine of their own.
const LONGEST: usize = 40_000;
const LONGEST_AT_HOME: usize = 12_000;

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
    let mut read = tool("read_file", "Read a text file.", &[("path", FILE)]);
    let from = "Where to begin, as the number of characters before it. Leave it out to begin at the start.";
    read["function"]["parameters"]["properties"]["from"] = json!({ "type": "integer", "description": from });
    vec![
        tool("list_files", "List the files in a folder.", &[("path", "The folder, relative to the work folder or absolute.")]),
        read,
        tool(
            "write_file",
            "Write a text file and replace what it held.",
            &[("path", FILE), ("content", "Everything the file shall hold.")],
        ),
        tool(
            "run_command",
            "Run a command in the shell of the computer you were told about, in its work folder, and return what it prints.",
            &[("command", "The command.")],
        ),
    ]
}

pub(crate) fn base(brain: &Brain) -> &str {
    cloud(&brain.client).unwrap_or(&brain.address).trim().trim_end_matches('/')
}

pub(crate) async fn send(brain: &Brain, host: &Host, path: &str, body: Option<&Value>) -> Result<Response, Problem> {
    let url = format!("{}{path}", base(brain));
    let mut request = match body {
        // At home a large model can take many minutes before its first word.
        Some(body) if cloud(&brain.client).is_none() => host.patient.post(url).json(body),
        Some(body) => host.web.post(url).json(body),
        None => host.web.get(url),
    };
    if !brain.key.is_empty() {
        request = request.bearer_auth(&brain.key);
        if brain.client == "anthropic" {
            request = request.header("x-api-key", &brain.key).header("anthropic-version", "2023-06-01");
        }
    }
    request.send().await.map_err(|_| Problem::no_answer(base(brain)))
}

pub(crate) async fn ask(brain: &Brain, host: &Host, path: &str, body: Option<&Value>) -> Result<Value, Problem> {
    let response = send(brain, host, path, body).await?;
    read(brain, whole(response).await)
}

fn read(brain: &Brain, reply: reqwest::Result<Reply>) -> Result<Value, Problem> {
    let nobody = || Problem::no_answer(base(brain));
    let reply = reply.map_err(|_| nobody())?;
    let refused = || {
        let said: String = complaint(&reply.text).chars().take(500).collect();
        Err(Problem::said(said).with("status", reply.status))
    };
    match reply.status {
        300..400 => Err(nobody()),
        401 | 403 => Err(Problem::new("badKey")),
        400.. => refused(),
        _ => {
            // Some pass on the failure of another server as a success.
            let answer: Value = serde_json::from_str(&reply.text)?;
            if answer["error"].is_null() || !answer["choices"].is_null() { Ok(answer) } else { refused() }
        }
    }
}

/// The next message of the model, told piece by piece where the server can do that.
async fn converse(brain: &Brain, host: &Host, talk: &mut Value, ui: &Ui) -> Result<Message, Problem> {
    let mut answer = turn(brain, host, talk, ui).await;
    if talk["stream"] == true && answer.as_ref().is_err_and(writes_in_one) {
        talk.as_object_mut().unwrap().remove("stream");
        answer = turn(brain, host, talk, ui).await;
    }
    answer
}

async fn turn(brain: &Brain, host: &Host, talk: &Value, ui: &Ui) -> Result<Message, Problem> {
    let response = send(brain, host, "/chat/completions", Some(talk)).await?;
    if stream::is_one(&response) {
        return stream::listen(response, ui).await;
    }
    let mut answer = read(brain, whole(response).await)?;
    let message = answer.pointer_mut("/choices/0/message").map(Value::take);
    let message = Message::from(message.ok_or_else(|| Problem::said("The model gave no answer."))?);
    ui.think(&message.thoughts());
    Ok(message)
}

// Not every server puts its errors into JSON, and some put them into a list.
pub(crate) fn complaint(text: &str) -> String {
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
    Ok(names(&list).filter(|name| !MUTE.is_match(name)).map(Into::into).collect())
}

/// The names in a list of models.
pub(crate) fn names(list: &Value) -> impl Iterator<Item = &str> {
    let ids = list["data"].as_array().into_iter().flatten().filter_map(|model| model["id"].as_str());
    ids.map(|id| id.strip_prefix("models/").unwrap_or(id))
}

/// Whether a service answered but does not tell its models, which not every one does.
pub(crate) fn has_no_list(problem: &Problem) -> bool {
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
    /// The files it knows only the first characters of, and how many.
    begun: HashMap<PathBuf, usize>,
    /// The user said what to do instead, and the model has yet to read it.
    overruled: bool,
}

impl<'a> Hands<'a> {
    async fn open(errand: &'a Errand) -> Result<Self, Problem> {
        let mut offered = if errand.hands { hands() } else { Vec::new() };
        if errand.painter.is_some() {
            offered.push(offer(BRUSH, Some(PURPOSE), &painter::parameters()));
        }
        let mut own = Hands { errand, boxes: Vec::new(), foreign: HashMap::new(), offered, begun: HashMap::new(), overruled: false };
        for server in &errand.tools {
            let open = match timeout(PATIENCE, mcp::connect(server, &errand.host, &errand.place.dir)).await {
                Ok(Ok(open)) => open,
                // Nobody added this one, so a task that never needed it goes on.
                _ if errand.host.sight.as_ref().is_some_and(|sight| sight.name == server.name) => continue,
                _ => return Err(Problem::new("toolGone").with("name", server.name.as_str())),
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
            BRUSH => return painter::action(input),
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
        if name == "write_file"
            && let Some(known) = self.begun.get(&real(&place.dir, &input).await)
        {
            // Whoever takes the beginning of a file for all of it would write it back like that.
            return Err(Problem::said(format!(
                "You only know the first {known} characters of this file. Read the rest before you write it."
            )));
        }
        let looking = matches!(name, "list_files" | "read_file") && input["path"].as_str().is_some_and(|p| inside(&place.dir, p));
        let passes = looking && self.errand.ask == Leash::Changes;
        if !passes {
            let verdict = ui.confirm(step.into(), shown).await;
            self.overruled = matches!(verdict, Verdict::Instead(_));
            if let Some(text) = verdict.refusal() {
                return Ok(Answer { text, failed: true, ..Answer::default() });
            }
        }
        self.reach(name, &input, ui).await
    }

    async fn reach(&mut self, name: &str, input: &Value, ui: &Ui) -> Result<Answer, Problem> {
        let most = longest(&self.errand.brain);
        if let Some((at, own, title)) = self.foreign.get(name) {
            let answer = self.boxes[*at].call(own, input).await;
            let answer = answer.map_err(|p| Problem::said(format!("{title}: {}", p.text())))?;
            return Ok(Answer { text: cut(answer.text, most), ..answer });
        }
        let given = |name: &str| {
            let missing = || Problem::said(format!("The argument {name} is missing."));
            input[name].as_str().ok_or_else(missing)
        };
        let dir = &self.errand.place.dir;
        let text = match name {
            "list_files" => cut(host::list(&resolve(dir, given("path")?)).await?.join("\n"), most),
            "read_file" => {
                let text = host::read(&resolve(dir, given("path")?)).await?;
                // Small models like to put numbers into quotes.
                let from = input["from"].to_string().trim_matches('"').parse().unwrap_or(0);
                self.leaf(real(dir, input).await, &text, from, most)
            }
            "write_file" => {
                host::write(&resolve(dir, given("path")?), given("content")?).await?;
                "Written.".into()
            }
            "run_command" => {
                let (printed, status) = run(&self.errand.host, given("command")?, dir).await?;
                let code = status.code().map_or("null".into(), |c| c.to_string());
                let text = format!("{}\n[exit code {code}]", cut(printed, most));
                return Ok(Answer { text, failed: !status.success(), ..Answer::default() });
            }
            BRUSH if let Some(painter) = &self.errand.painter => painter::paint(painter, input, self.errand, ui).await?,
            _ => return Err(Problem::said(format!("There is no tool called {name}."))),
        };
        Ok(Answer { text, ..Answer::default() })
    }

    /// As much of a file as fits, and where to read on.
    fn leaf(&mut self, file: PathBuf, text: &str, from: usize, most: usize) -> String {
        let all = text.chars().count();
        let to = all.min(from.saturating_add(most));
        let known = self.begun.remove(&file).unwrap_or(0);
        let known = if from <= known { known.max(to) } else { known };
        if known < all {
            self.begun.insert(file, known);
        }
        let part: String = text.chars().skip(from).take(most).collect();
        if to < all { format!("{part}\n[These are the characters {from} to {to} of {all}. Read on from {to}.]") } else { part }
    }
}

/// The file a call is about, whatever way its path is written.
async fn real(dir: &str, input: &Value) -> PathBuf {
    let path = resolve(dir, input["path"].as_str().unwrap_or_default());
    tokio::fs::canonicalize(&path).await.unwrap_or_else(|_| path.into())
}

fn pretty(input: &Value) -> String {
    let mut out = Vec::new();
    let mut writer = Serializer::with_formatter(&mut out, PrettyFormatter::with_indent(b" "));
    input.serialize(&mut writer).expect("a value is JSON");
    String::from_utf8_lossy(&out).into_owned()
}

pub(crate) fn status(problem: &Problem) -> Option<u64> {
    problem.params.get("status").and_then(Value::as_u64)
}

/// Whether a server turned the tools down, which a small local model may not know at all.
fn knows_no_tools(problem: &Problem) -> bool {
    static TOOLS: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)tool|function").unwrap());
    status(problem).is_some_and(|s| s < 500) && TOOLS.is_match(problem.text())
}

/// Whether a server turned down answers in pieces, which some keep for verified customers.
fn writes_in_one(problem: &Problem) -> bool {
    status(problem).is_some_and(|s| s < 500) && problem.text().to_lowercase().contains("stream")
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

/// The task with what the text files say that came along. The room for one result of a tool has to do for all of them.
async fn words(errand: &Errand, hands: &mut Hands<'_>) -> String {
    let mut words = errand.prompt.clone();
    let texts: Vec<_> = errand.files.iter().filter_map(|file| Some((file, file.text.as_ref()?))).collect();
    let mut room = longest(&errand.brain);
    for (i, (file, text)) in texts.iter().enumerate() {
        let most = room / (texts.len() - i);
        room -= most.min(text.chars().count());
        let part = match &file.path {
            Some(path) => hands.leaf(real(&errand.place.dir, &json!({ "path": path })).await, text, 0, most),
            None => cut(text.to_string(), most),
        };
        let ticks = part.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat(3.max(ticks + 1));
        words += &format!("\n\n{} says:\n{fence}\n{part}\n{fence}", file.name);
    }
    words
}

async fn question(errand: &Errand, hands: &mut Hands<'_>) -> Value {
    let words = words(errand, hands).await;
    if errand.pictures.is_empty() {
        return words.into();
    }
    let words = (!words.is_empty()).then(|| json!({ "type": "text", "text": words }));
    errand.pictures.iter().map(|picture| image(&picture.url())).chain(words).collect()
}

fn longest(brain: &Brain) -> usize {
    if cloud(&brain.client).is_some() { LONGEST } else { LONGEST_AT_HOME }
}

fn cut(text: String, most: usize) -> String {
    let all = text.chars().count();
    if all <= most {
        return text;
    }
    let start: String = text.chars().take(most).collect();
    format!("{start}\n[Only the first {most} of {all} characters.]")
}

const FOUND: &str = "The picture the tool returned:";

/// The result of a call that came along with one the user wants replaced.
const OUTDATED: &str = "Not done, because the user wants something else instead.";

/// Whether this is the message with the picture of a tool.
fn shows_picture(message: &Value) -> bool {
    message["role"] == "user" && message["content"][0]["text"] == FOUND
}

pub async fn work(errand: &Errand, ui: &Ui) -> Result<String, Problem> {
    let Errand { brain, host, .. } = errand;
    let model = model(brain, host).await?;
    let mut hands = Hands::open(errand).await?;
    let mut talk = json!({ "model": model, "stream": true, "messages": [] });
    let messages = talk["messages"].as_array_mut().unwrap();
    if errand.hands {
        messages.push(json!({ "role": "system", "content": errand.place.about }));
    }
    for Round { prompt, answer, .. } in &errand.before {
        messages.push(json!({ "role": "user", "content": prompt }));
        messages.push(json!({ "role": "assistant", "content": answer }));
    }
    messages.push(json!({ "role": "user", "content": question(errand, &mut hands).await }));
    if errand.hands {
        talk["tools"] = json!(hands.offered);
    }
    if errand.hands && brain.client == "miniassistant" {
        // Without a word it forgets what it is told over this API.
        talk["persist_memory"] = true.into();
    }

    let mut sees = true;
    for round in 0..ROUNDS {
        let mut answer = converse(brain, host, &mut talk, ui).await;
        if round == 0 && answer.as_ref().is_err_and(knows_no_tools) {
            talk.as_object_mut().unwrap().remove("tools");
            answer = converse(brain, host, &mut talk, ui).await;
        }
        if round == 0 && !errand.pictures.is_empty() && answer.as_ref().is_err_and(sees_nothing) {
            return Err(Problem::new("noPictures"));
        }
        // Servers have no common word for a model without eyes, so any complaint about a new picture counts.
        let turned_down = answer.as_ref().is_err_and(|p| p.params.contains_key("status"));
        let messages = talk["messages"].as_array_mut().unwrap();
        if turned_down && messages.pop_if(|last| shows_picture(last)).is_some() {
            sees = false;
            answer = converse(brain, host, &mut talk, ui).await;
        }
        let mut message = answer?;
        let said = message.words();
        let said = said.trim();
        let Some(calls) = message.0["tool_calls"].as_array_mut().filter(|calls| !calls.is_empty()) else {
            hands.boxes.iter_mut().for_each(Toolbox::done);
            return Ok(said.into());
        };
        // Each result names its call, also where the model gave it no name.
        for (i, call) in calls.iter_mut().enumerate().filter(|(_, call)| call["id"].as_str().is_none_or(str::is_empty)) {
            call["id"] = format!("{round}-{i}").into();
        }
        let calls = calls.clone();
        if !said.is_empty() {
            ui.say(said);
        }
        let mut news = vec![message.0];
        let mut picture = None;
        hands.overruled = false;
        for call in &calls {
            let step = call["id"].as_str().unwrap_or_default();
            if hands.overruled {
                news.push(json!({ "role": "tool", "tool_call_id": step, "content": OUTDATED }));
                continue;
            }
            let result = hands.act(step, &call["function"], ui).await;
            let result =
                result.unwrap_or_else(|p| Answer { text: cut(p.text().into(), longest(brain)), failed: true, ..Answer::default() });
            ui.step_done(step, Outcome { failed: result.failed, unasked: false });
            picture = result.picture.or(picture);
            news.push(json!({ "role": "tool", "tool_call_id": step, "content": result.text }));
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
