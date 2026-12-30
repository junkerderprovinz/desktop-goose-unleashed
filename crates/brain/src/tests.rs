use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;

use crate::catalog::{Agent, agent};
use crate::errand::{greet_with, ponder, work_with};
use crate::host::{Host, Secrets};
use crate::job::Outcome;
use crate::settings::{Brain, Id, Leash, Task, Tool};
use crate::{Event, Job, Problem, Verdict, grant, greet, knock, models};

mod pictures;

/// Keys that live as long as the test.
#[derive(Default)]
pub struct Keys(pub HashMap<String, String>);

impl Keys {
    pub fn with<const N: usize>(keys: [(&str, &str); N]) -> Self {
        Keys(keys.map(|(id, key)| (id.into(), key.into())).into())
    }
}

impl Secrets for Keys {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        Ok(self.0.get(id).cloned())
    }

    fn keep(&self, _id: &str, _value: &str) -> io::Result<()> {
        unreachable!("no test keeps a key")
    }
}

/// A key ring somebody left locked.
struct Locked;

impl Secrets for Locked {
    fn get(&self, _id: &str) -> io::Result<Option<String>> {
        Err(io::ErrorKind::PermissionDenied.into())
    }

    fn keep(&self, _id: &str, _value: &str) -> io::Result<()> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

/// Serves on a free port of this machine and returns the address.
pub async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

fn script(name: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test").join(name);
    format!("node \"{}\"", file.display())
}

fn from<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

struct Played {
    heard: Vec<Event>,
    how: Result<String, Problem>,
}

impl Played {
    fn asked(&self) -> usize {
        let questions = self.heard.iter();
        questions.filter(|e| matches!(e, Event::Confirm(..))).count()
    }

    fn last(&self) -> Value {
        self.rest().as_array_mut().unwrap().pop().unwrap()
    }

    /// What was written and what was thought, piece by piece.
    fn pieces(&self) -> (Vec<&str>, Vec<&str>) {
        let written = self.heard.iter().filter_map(|e| if let Event::Write(piece) = e { Some(&piece[..]) } else { None });
        let thought = self.heard.iter().filter_map(|e| if let Event::Think(piece) = e { Some(&piece[..]) } else { None });
        (written.collect(), thought.collect())
    }

    /// Everything but the pieces.
    fn rest(&self) -> Value {
        json!(self.heard.iter().filter(|e| !matches!(e, Event::Write(_) | Event::Think(_))).collect::<Vec<_>>())
    }

    /// What a fake agent says about how it was treated.
    fn told(&self) -> Value {
        serde_json::from_str(self.how.as_ref().unwrap()).unwrap()
    }

    fn problem(&self) -> &str {
        self.how.as_ref().map_or_else(|p| p.id, |_| "")
    }
}

struct Stage {
    folder: TempDir,
    host: Host,
}

impl Stage {
    fn new() -> Self {
        Stage::with(Keys::default())
    }

    fn with(keys: Keys) -> Self {
        Stage { folder: tempfile::tempdir().unwrap(), host: Host::server(keys) }
    }

    fn dir(&self) -> &str {
        self.folder.path().to_str().unwrap()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    /// Runs a task to its end and answers every question alike.
    async fn play(&self, agent: Agent, task: Value, answer: bool) -> Played {
        self.play_with(agent, task, |job, id| job.answer(id, Verdict::of(answer, None))).await
    }

    /// Runs a task to its end and leaves it to `react` whether and how to answer when a question comes up.
    async fn play_with(&self, agent: Agent, mut task: Value, mut react: impl FnMut(&Job, &str)) -> Played {
        if task["prompt"].is_null() {
            task["prompt"] = "Write a list".into();
        }
        let task = Task { folder: self.dir().into(), ..from(task) };
        let mut job = work_with(agent, task, &self.host);
        let mut heard = Vec::new();
        while let Some(event) = job.next().await {
            if let Event::Done(how) = event {
                return Played { heard, how };
            }
            if let Event::Confirm(id, _) = &event {
                react(&job, id);
            }
            heard.push(event);
        }
        panic!("the task ended without a word");
    }

    async fn act(&self, fake: Fake, answer: bool) -> Played {
        let Fake { agent, task } = fake;
        self.play(agent, task, answer).await
    }
}

/// A task for test/fake-acp.mjs.
struct Fake {
    agent: Agent,
    task: Value,
}

fn fake(behaviour: Value) -> Fake {
    let behaviour: &'static str = behaviour.to_string().leak();
    Fake {
        agent: Agent { env: Some(("FAKE", behaviour)), ..agent("own") },
        task: json!({ "brain": { "id": 1, "command": script("fake-acp.mjs") } }),
    }
}

impl Fake {
    fn mode(mut self, mode: &'static str) -> Self {
        self.agent.mode = Some(mode);
        self
    }

    fn at_least(mut self, version: &'static str) -> Self {
        self.agent.at_least = Some(version);
        self
    }

    fn ask(mut self, ask: &str) -> Self {
        self.task["ask"] = ask.into();
        self
    }

    fn tools(mut self, tools: Value) -> Self {
        self.task["tools"] = tools;
        self
    }
}

#[tokio::test]
async fn an_acp_agent_asks_and_a_yes_counts_once_only() {
    let played = Stage::new().act(fake(json!({})), true).await;
    let rest = played.rest();
    assert_eq!(rest[0], json!({ "event": "say", "args": ["Let me write."] }));
    assert_eq!(rest[2]["args"][1]["title"], "Write list.txt");
    let last = json!({ "event": "stepDone", "args": ["c1", { "failed": false, "unasked": false }] });
    assert_eq!(played.last(), last);
    assert_eq!(played.told()["picked"], "once");
}

#[tokio::test]
async fn an_acp_agent_is_heard_while_it_writes_and_thinks() {
    let played = Stage::new().act(fake(json!({ "thinks": true })), true).await;
    let (written, thought) = played.pieces();
    assert_eq!(written[..2], ["Let me ", "write."]);
    assert_eq!(thought, ["Milk, ", "I guess."]);
    assert_eq!(json!(played.heard[2]), json!({ "event": "write", "args": ["Let me "] }));
}

#[tokio::test]
async fn a_no_reaches_the_acp_agent() {
    let played = Stage::new().act(fake(json!({})), false).await;
    assert_eq!(played.told()["picked"], "no");
    assert_eq!(played.last()["args"][1]["failed"], true);
}

fn instead(text: &str) -> Verdict {
    Verdict::Instead(text.into())
}

#[tokio::test]
async fn an_acp_agent_goes_on_with_what_the_user_wants_instead() {
    let Fake { agent, task } = fake(json!({}));
    let mut verdicts = [instead("Only milk"), Verdict::Yes].into_iter();
    let played = Stage::new().play_with(agent, task, |job, id| job.answer(id, verdicts.next().unwrap())).await;
    assert_eq!(played.asked(), 2);
    let told = played.told();
    assert_eq!((&told["asked"], &told["picked"]), (&json!([{ "type": "text", "text": "Only milk" }]), &json!("once")));
}

#[tokio::test]
async fn a_word_instead_ends_the_turn_of_an_acp_agent_with_every_question_in_it() {
    let answered_both = |job: &Job, id: &str| {
        if id == "x1" {
            ["c1", "x1"].into_iter().for_each(|id| job.answer(id, instead("Only milk")));
        }
    };
    let answered_one = |job: &Job, id: &str| {
        if id == "x1" {
            job.answer("c1", instead("Only milk"));
        }
    };
    for react in [&answered_both as &dyn Fn(&Job, &str), &answered_one] {
        let Fake { agent, task } = fake(json!({ "insists": true }));
        let played = Stage::new().play_with(agent, task, react).await;
        assert_eq!(played.asked(), 2);
        let told = played.told();
        assert_eq!(told["asked"], json!([{ "type": "text", "text": "Only milk" }]));
        assert_eq!(told["outcomes"], json!([[900, "no"], [901, "cancelled"], [902, "cancelled"]]));
        for step in ["x1", "x2"] {
            let over = Event::StepDone(step.into(), Outcome { failed: true, unasked: false });
            assert!(played.heard.contains(&over), "{step}");
        }
    }
}

#[tokio::test]
async fn an_acp_agent_is_put_into_its_strict_mode_first() {
    let fake = fake(json!({ "modes": ["auto", "ask"] })).mode("ask");
    assert_eq!(Stage::new().act(fake, true).await.told()["mode"], "ask");
}

#[tokio::test]
async fn an_acp_agent_without_the_strict_mode_gets_no_task() {
    let fake = fake(json!({ "modes": ["auto"] })).mode("ask");
    let played = Stage::new().act(fake, true).await;
    assert_eq!(played.problem(), "noLeash");
    assert!(played.heard.is_empty());
}

#[tokio::test]
async fn a_change_nobody_was_asked_about_is_marked() {
    let played = Stage::new().act(fake(json!({ "unasked": true })), true).await;
    assert_eq!(played.last()["args"][1]["unasked"], true);
}

#[tokio::test]
async fn reading_in_the_work_folder_passes_when_only_changes_are_asked_about() {
    let stage = Stage::new();
    for (kind, ask, asked) in [("read", "changes", 0), ("read", "always", 1), ("edit", "changes", 1)] {
        let fake = fake(json!({ "kind": kind })).ask(ask);
        assert_eq!(stage.act(fake, true).await.asked(), asked, "{kind} {ask}");
    }
}

#[tokio::test]
async fn an_acp_agent_off_the_leash_works_without_a_question_and_nothing_is_marked() {
    let stage = Stage::new();
    let played = stage.act(fake(json!({})).ask("never"), false).await;
    assert_eq!(played.asked(), 0);
    assert_eq!(played.told()["picked"], "once");
    let fine = json!({ "failed": false, "unasked": false });
    assert_eq!(played.last()["args"][1], fine);
    let fake = fake(json!({ "unasked": true })).ask("never");
    assert_eq!(stage.act(fake, true).await.last()["args"][1], fine);
}

#[tokio::test]
async fn a_question_shows_what_an_acp_agent_is_up_to_however_it_tells() {
    let stage = Stage::new();
    let text = |t: &str| json!({ "type": "content", "content": { "type": "text", "text": t } });
    let diff = json!({ "type": "diff", "path": "list.txt", "newText": "milk" });
    let raw = json!({ "path": "list.txt", "content": "milk", "lines": [1, 2] });
    for (shown, detail) in [
        (json!({ "rawInput": { "command": ["rm", "list.txt"] } }), "rm list.txt"),
        (json!({ "content": [diff] }), "milk"),
        (json!({ "content": [text("rm list.txt"), text("in the work folder")] }), "rm list.txt\nin the work folder"),
        (json!({ "rawInput": raw }), "path: list.txt\ncontent: milk\nlines: [1,2]"),
    ] {
        let played = stage.act(fake(json!({ "shown": shown })), true).await;
        let question = played.heard.iter().map(|e| json!(e));
        let question = question.into_iter().find(|e| e["event"] == "confirm");
        assert_eq!(question.unwrap()["args"][1]["detail"], detail);
    }
}

#[tokio::test]
async fn a_question_shows_every_file_an_acp_agent_changes_and_what_goes_away() {
    let stage = Stage::new();
    let diff = |path: &str, old: Value, new: &str| json!({ "type": "diff", "path": path, "oldText": old, "newText": new });
    let gone = diff("list.txt", "milk\neggs\nbread".into(), "milk\nbread");
    let new = diff("new.txt", json!(null), "honk");
    let empty = diff("old.txt", "one\ntwo".into(), "");
    for (content, detail) in [
        (json!([gone]), "- eggs"),
        (json!([empty]), "- one\n- two"),
        (json!([diff("a.txt", "one\ntwo\nthree".into(), "one\n2\n2.5\nthree")]), "- two\n+ 2\n+ 2.5"),
        (json!([gone, new, empty]), "list.txt\n- eggs\n\nnew.txt\nhonk\n\nold.txt\n- one\n- two"),
    ] {
        let played = stage.act(fake(json!({ "shown": { "content": content } })), true).await;
        let question = played.heard.iter().map(|e| json!(e)).find(|e| e["event"] == "confirm");
        assert_eq!(question.unwrap()["args"][1]["detail"], detail);
    }
}

#[tokio::test]
async fn reading_outside_of_the_work_folder_is_asked_about_and_so_is_reading_who_knows_where() {
    let stage = Stage::new();
    let secret = std::env::temp_dir().join("secret.txt");
    for key in ["file_path", "target"] {
        let shown = json!({ "rawInput": { key: secret } });
        let behaviour = json!({ "kind": "read", "nowhere": true, "shown": shown });
        let played = stage.act(fake(behaviour).ask("changes"), true).await;
        assert_eq!(played.asked(), 1, "{key}");
    }
}

mod attachments;

const SHOTS: [&str; 2] = ["data:image/png;base64,Zmlyc3Q=", "data:image/jpeg;base64,c2Vjb25k"];

#[tokio::test]
async fn an_acp_agent_with_eyes_gets_the_pictures_in_front_of_the_words() {
    let mut fake = fake(json!({ "sees": true }));
    fake.task["pictures"] = json!(SHOTS);
    let png = json!({ "type": "image", "mimeType": "image/png", "data": "Zmlyc3Q=" });
    let jpeg = json!({ "type": "image", "mimeType": "image/jpeg", "data": "c2Vjb25k" });
    let words = json!({ "type": "text", "text": "Write a list" });
    assert_eq!(Stage::new().act(fake, true).await.told()["asked"], json!([png, jpeg, words]));
}

#[tokio::test]
async fn an_acp_agent_without_eyes_gets_no_task_with_a_picture() {
    let mut fake = fake(json!({}));
    fake.task["pictures"] = json!(SHOTS);
    let played = Stage::new().act(fake, true).await;
    assert_eq!(played.problem(), "noPictures");
    assert!(played.heard.is_empty());
}

#[tokio::test]
async fn an_acp_agent_that_stops_after_a_no_has_not_failed() {
    let stage = Stage::new();
    let played = stage.act(fake(json!({ "sulks": true })), false).await;
    assert_eq!(played.how, Ok(String::new()));
    let behaviour = json!({ "sulks": true, "unasked": true, "kind": "read" });
    assert_eq!(stage.act(fake(behaviour), true).await.problem(), "ended");
}

#[tokio::test]
async fn an_acp_agent_that_is_too_old_or_not_signed_in_says_so() {
    let stage = Stage::new();
    let aged = |version: &str| fake(json!({ "version": version })).at_least("1.0.105");
    assert_eq!(stage.act(aged("1.0.81"), true).await.problem(), "tooOld");
    assert_eq!(stage.act(aged("1.1.0"), true).await.problem(), "");
    let locked = fake(json!({ "locked": true }));
    assert_eq!(stage.act(locked, true).await.problem(), "signIn");
}

#[tokio::test]
async fn tools_reach_the_acp_agent_with_their_key() {
    let stage = Stage::with(Keys::with([("k", "sesame")]));
    let fake = fake(json!({})).tools(json!([
        { "id": "k", "client": "server", "name": "My notes", "address": "http://notes/mcp" },
        { "client": "program", "name": "w", "command": "node \"my tool.js\" -x" },
    ]));
    let servers = stage.act(fake, true).await.told()["servers"].take();
    let headers = json!([{ "name": "Authorization", "value": "Bearer sesame" }]);
    let notes = json!({ "type": "http", "name": "My-notes", "url": "http://notes/mcp", "headers": headers });
    assert_eq!(servers[0], notes);
    let args = servers[1]["args"].as_array().unwrap();
    assert_eq!(args[args.len() - 2..], ["my tool.js", "-x"]);
}

#[tokio::test]
async fn a_tool_started_for_the_acp_agent_brings_its_environment_along() {
    let stage = Stage::with(Keys::with([("t:TOKEN", "sesame")]));
    let fake = fake(json!({})).tools(json!([{
        "id": "t",
        "client": "found",
        "name": "n",
        "command": "node notes.js",
        "env": { "VAULT": "home" },
        "asks": [{ "name": "VAULT" }, { "name": "TOKEN", "secret": true }],
    }]));
    let env = json!([{ "name": "VAULT", "value": "home" }, { "name": "TOKEN", "value": "sesame" }]);
    assert_eq!(stage.act(fake, true).await.told()["servers"][0]["env"], env);
}

#[tokio::test]
async fn tools_of_the_same_name_stay_apart() {
    let tool = json!({ "client": "server", "address": "http://notes/mcp" });
    let fake = fake(json!({})).tools(json!([tool, tool]));
    let servers = Stage::new().act(fake, true).await.told()["servers"].take();
    assert_eq!(servers[0]["name"], "server");
    assert_eq!(servers[1]["name"], "server-2");
}

#[tokio::test]
async fn a_locked_key_ring_stops_only_what_needs_a_key() {
    let stage = Stage { host: Host::server(Locked), ..Stage::new() };
    let tool = |more: Value| fake(json!({})).tools(json!([more]));
    let program = json!({ "id": 5, "client": "program", "name": "w", "command": "node tool.js" });
    assert_eq!(stage.act(tool(program), true).await.problem(), "");
    let server = json!({ "id": 5, "client": "server", "address": "http://notes/mcp" });
    assert_eq!(stage.act(tool(server), true).await.problem(), "said");
    let model = json!({ "brain": { "id": 2, "client": "ollama", "address": "http://127.0.0.1:1", "model": "small" } });
    assert_eq!(stage.play(agent("ollama"), model, true).await.problem(), "said");
}

#[tokio::test]
async fn a_tilde_in_the_work_folder_is_the_home_of_the_user() {
    let place = Host::desk(Keys::default()).prepare("~", false).await.unwrap();
    assert_eq!(Path::new(&place.dir), std::env::home_dir().unwrap());
}

/// The computer somebody sits at, with a program that shows its windows.
fn desk() -> Stage {
    let host = Host::desk(Keys::default()).with_sight("goose".into(), vec!["--sight".into()], vec![("DISPLAY".into(), ":0".into())]);
    Stage { host, ..Stage::new() }
}

#[tokio::test]
async fn a_brain_at_a_desk_can_see_its_windows_unless_that_is_switched_off() {
    let stage = desk();
    let tool = json!({ "client": "server", "name": "knightsight", "address": "http://notes/mcp" });
    let mut seeing = fake(json!({})).tools(json!([tool]));
    seeing.task["sight"] = true.into();
    let servers = stage.act(seeing, true).await.told()["servers"].take();
    let env = json!([{ "name": "DISPLAY", "value": ":0" }]);
    assert_eq!(servers[0], json!({ "name": "knightsight", "command": "goose", "args": ["--sight"], "env": env }));
    assert_eq!(servers[1]["name"], "knightsight-2");
    assert_eq!(stage.act(fake(json!({})), true).await.told()["servers"], json!([]));
}

#[tokio::test]
async fn a_model_does_its_task_even_when_nothing_can_show_it_the_windows() {
    let mut chat = Chat::new().await;
    chat.stage.host = Host::desk(Keys::default()).with_sight("no-such-goose".into(), vec![], vec![]);
    chat.model.says([say("Done.")]);
    assert_eq!(chat.play(json!({ "sight": true }), true).await.how, Ok("Done.".into()));
}

#[tokio::test]
async fn only_a_brain_that_can_see_the_windows_hears_about_them() {
    let about = async |stage: &Stage, sight: bool| {
        let task = json!({ "brain": claude(""), "sight": sight });
        let told = stage.play(agent("claude-code"), task, true).await.told();
        told["about"].as_str().unwrap().contains("windows on the user's computer")
    };
    assert!(about(&desk(), true).await);
    assert!(!about(&desk(), false).await);
    assert!(!about(&Stage::new(), true).await);
}

#[tokio::test]
async fn greet_names_the_agent_or_says_that_nobody_is_there() {
    let stage = Stage::new();
    let Fake { agent, task } = fake(json!({}));
    let brain: Brain = from(task["brain"].clone());
    let hello = greet_with(agent, brain, stage.dir(), &stage.host).await;
    assert_eq!(hello, Ok("Fake 1.2.3".into()));
    let nobody = from(json!({ "id": 1, "client": "own", "command": "no-such-goose" }));
    let problem = greet(nobody, stage.dir(), &stage.host).await.unwrap_err();
    assert_eq!(problem.id, "notHere");
}

#[tokio::test]
async fn a_stopped_task_takes_its_programs_with_it() {
    let stage = Stage::new();
    let wait = "require('fs').writeFileSync('here', ''); setTimeout(() => \
        require('fs').writeFileSync('still-here', ''), 3000)";
    let task = Task {
        brain: from(json!({ "client": "own", "command": format!("node -e \"{wait}\"") })),
        folder: stage.dir().into(),
        ..Task::default()
    };
    let job = crate::work(task, &stage.host);
    while !stage.path("here").exists() {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    drop(job);
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    assert!(!stage.path("still-here").exists());
}

/// Stops a task at its first question and waits for the file that shows it was asked to stop.
async fn hears_of_the_end(agent: Agent, task: Value) -> bool {
    let stage = Stage::new();
    let task = Task { folder: stage.dir().into(), prompt: "Write a list".into(), ..from(task) };
    let mut job = work_with(agent, task, &stage.host);
    while !matches!(job.next().await, Some(Event::Confirm(..))) {}
    drop(job);
    for _ in 0..40 {
        if stage.path("cancelled").exists() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

#[tokio::test]
async fn an_agent_hears_that_its_task_was_stopped() {
    let Fake { agent: acp, task } = fake(json!({}));
    assert!(hears_of_the_end(acp, task).await);
    assert!(hears_of_the_end(agent("claude-code"), json!({ "brain": claude("") })).await);
}

#[tokio::test]
async fn a_stopped_task_takes_along_what_lost_its_parent() {
    let stage = Stage::new();
    // On Windows node would end a child with itself unless that is detached.
    let start = "require('child_process').spawn(process.execPath, ['late.js'], \
        { stdio: 'ignore', detached: process.platform === 'win32' }).unref()";
    std::fs::write(stage.path("start.js"), start).unwrap();
    let late = "require('fs').writeFileSync('here', ''); setTimeout(() => require('fs').writeFileSync('still-here', ''), 3000)";
    std::fs::write(stage.path("late.js"), late).unwrap();
    let command = "node -e \"require('child_process').spawnSync('node', ['start.js']); setTimeout(() => {}, 20000)\"";
    let brain = from(json!({ "client": "own", "command": command }));
    let job = crate::work(Task { brain, folder: stage.dir().into(), ..Task::default() }, &stage.host);
    while !stage.path("here").exists() {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    drop(job);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(!stage.path("still-here").exists());
}

fn claude(more: &str) -> Value {
    let command = format!("{}{more}", script("fake-claude.mjs"));
    json!({ "id": 3, "client": "claude-code", "command": command })
}

#[tokio::test]
async fn claude_asks_before_it_writes_and_hears_the_answer() {
    let stage = Stage::new();
    let play = async |ask: &str, answer| {
        let task = json!({ "brain": claude(""), "ask": ask });
        stage.play(agent("claude-code"), task, answer).await
    };
    let input = json!({ "file_path": "list.txt", "content": "milk" });
    let write = json!({ "tool": "Write", "input": input });
    let yes = play("always", true).await;
    assert_eq!(
        yes.rest(),
        json!([
            { "event": "say", "args": ["Let me write."] },
            { "event": "step", "args": ["t1", write] },
            { "event": "confirm", "args": ["t1", write] },
            { "event": "stepDone", "args": ["t1", { "failed": false, "unasked": false }] },
        ])
    );
    let told = yes.told();
    assert_eq!(told["prompt"], "Write a list");
    assert!(told["about"].as_str().unwrap().contains("speech bubble"));
    assert!(told["about"].as_str().unwrap().contains("Before you use the first tool"));
    assert_eq!((&told["asks"], &told["hook"]), (&json!(true), &json!("ask")));
    assert_eq!(told["updatedInput"], input);

    let no = play("changes", false).await;
    assert_eq!(no.last()["args"][1]["failed"], true);
    let told = no.told();
    assert_eq!((&told["asks"], &told["behavior"]), (&json!(false), &json!("deny")));
}

#[tokio::test]
async fn claude_reads_in_every_refusal_what_the_user_wants_instead() {
    let task = json!({ "brain": claude(" --twice") });
    let played = Stage::new().play_with(agent("claude-code"), task, |job, id| job.answer(id, instead("Only milk"))).await;
    let told = played.told();
    assert_eq!((played.asked(), &told["behavior"]), (2, &json!("deny")));
    let refusals: Vec<String> = from(told["refusals"].clone());
    assert_eq!(refusals.len(), 2);
    assert!(refusals.iter().all(|refusal| refusal.contains("declined") && refusal.ends_with("Only milk")));
}

#[tokio::test]
async fn claude_is_heard_while_it_writes_and_thinks_but_its_helpers_are_not() {
    let played = Stage::new().play(agent("claude-code"), json!({ "brain": claude("") }), true).await;
    assert_eq!(played.pieces(), (vec!["Let me ", "write."], vec!["Milk?"]));
}

#[tokio::test]
async fn claude_sees_the_pictures_of_a_task_even_without_a_word() {
    let task = json!({ "brain": claude(""), "prompt": "", "pictures": [SHOTS[1]] });
    let told = Stage::new().play(agent("claude-code"), task, true).await.told();
    let source = json!({ "type": "base64", "media_type": "image/jpeg", "data": "c2Vjb25k" });
    assert_eq!(told["prompt"], json!([{ "type": "image", "source": source }]));
}

#[tokio::test]
async fn the_keys_of_the_tools_do_not_lie_next_to_the_work_of_claude() {
    let stage = Stage::with(Keys::with([("k", "sesame"), ("t:TOKEN", "honk")]));
    let task = json!({
        "brain": claude(""),
        "tools": [
            { "id": "k", "client": "server", "name": "notes", "address": "http://notes/mcp" },
            {
                "id": "t",
                "client": "found",
                "name": "sky",
                "command": "sky",
                "asks": [{ "name": "TOKEN", "secret": true }],
            },
        ],
    });
    let told = stage.play(agent("claude-code"), task, true).await.told();
    let headers = json!({ "Authorization": "Bearer ${GOOSE_TOOL_KEY_0}" });
    assert_eq!(told["tools"]["notes"]["headers"], headers);
    let env = json!({ "TOKEN": "${GOOSE_TOOL_ENV_1_0}" });
    assert_eq!(told["tools"]["sky"]["env"], env);
    let secrets: HashMap<String, String> = from::<Vec<_>>(told["secrets"].clone()).into_iter().collect();
    assert_eq!(secrets["GOOSE_TOOL_KEY_0"], "sesame");
    assert_eq!(secrets["GOOSE_TOOL_ENV_1_0"], "honk");
}

#[tokio::test]
async fn two_tasks_for_claude_in_one_folder_do_not_mix_and_leave_nothing_behind() {
    let stage = Stage::new();
    let play = async |name: &str| {
        let tool = json!({ "client": "server", "name": name, "address": "http://notes/mcp" });
        let task = json!({ "brain": claude(" --waits"), "helper": "goose", "name": name, "tools": [tool] });
        stage.play(agent("claude-code"), task, true).await.told()
    };
    let (honk, quack) = tokio::join!(play("Honk"), play("Quack"));
    for (told, name) in [(honk, "Honk"), (quack, "Quack")] {
        assert!(told["about"].as_str().unwrap().contains(&format!("calls you {name}.")));
        assert_eq!(told["tools"].as_object().unwrap().keys().collect::<Vec<_>>(), [name]);
    }
    assert_eq!(std::fs::read_dir(stage.dir()).unwrap().count(), 0);
}

#[tokio::test]
async fn claude_that_quits_or_is_not_there_says_so() {
    let stage = Stage::new();
    let brain: Brain = from(claude(""));
    assert_eq!(greet(brain, stage.dir(), &stage.host).await, Ok("".into()));
    let task = json!({ "brain": claude(" --quits") });
    let played = stage.play(agent("claude-code"), task, true).await;
    assert_eq!(played.problem(), "ended");
    let nobody = json!({ "brain": { "command": "no-such-goose" } });
    let played = stage.play(agent("claude-code"), nobody, true).await;
    assert_eq!(played.problem(), "notHere");
}

/// A model server that answers with the prepared messages, one after the other.
#[derive(Clone, Default)]
struct Model {
    script: Arc<Mutex<Vec<Value>>>,
    asked: Arc<Mutex<Vec<Value>>>,
}

impl Model {
    async fn answer(State(model): State<Model>, uri: Uri, headers: HeaderMap, body: String) -> impl IntoResponse + use<> {
        let plain = [(CONTENT_TYPE, "application/json")];
        if headers.get("authorization").is_some_and(|a| a == "Bearer wrong") {
            return (StatusCode::UNAUTHORIZED, plain, "{}".into());
        }
        if uri.path() == "/v1/models" {
            let models = json!({ "data": [{ "id": "small" }, { "id": "big" }] });
            return (StatusCode::OK, plain, models.to_string());
        }
        model.asked.lock().unwrap().push(from(body.parse().unwrap()));
        let next = model.script.lock().unwrap().remove(0);
        if next["error"].is_string() {
            let error = json!({ "error": { "message": next["error"] } });
            return (StatusCode::BAD_REQUEST, plain, error.to_string());
        }
        if let Some(pieces) = next.as_array() {
            let line = |piece: &Value| {
                format!("data: {}\n\n", if piece["error"].is_null() { json!({ "choices": [{ "delta": piece }] }) } else { piece.clone() })
            };
            let lines: String = pieces.iter().map(line).collect();
            return (StatusCode::OK, [(CONTENT_TYPE, "text/event-stream")], format!(": wait\n\n{lines}data: [DONE]\n\n"));
        }
        let answer = json!({ "choices": [{ "message": next }] });
        (StatusCode::OK, plain, answer.to_string())
    }

    async fn start(&self) -> Value {
        let app = Router::new().fallback(Model::answer).with_state(self.clone());
        let address = format!("{}/v1/", serve(app).await);
        json!({ "id": 2, "client": "ollama", "address": address, "model": "" })
    }

    fn says(&self, script: impl IntoIterator<Item = Value>) {
        *self.script.lock().unwrap() = script.into_iter().collect();
    }

    fn asked(&self) -> Value {
        self.asked.lock().unwrap().last().unwrap().clone()
    }

    /// What the last tool gave back.
    fn result(&self) -> String {
        let asked = self.asked();
        let last = asked["messages"].as_array().unwrap().last().unwrap();
        last["content"].as_str().unwrap().into()
    }

    fn instructions(&self) -> String {
        let asked = self.asked();
        asked["messages"][0]["content"].as_str().unwrap().into()
    }
}

fn call(name: &str, input: Value) -> Value {
    let function = json!({ "name": name, "arguments": input.to_string() });
    let call = json!({ "id": format!("id-{name}"), "type": "function", "function": function });
    json!({ "role": "assistant", "content": null, "tool_calls": [call] })
}

fn say(text: &str) -> Value {
    json!({ "role": "assistant", "content": text })
}

/// A stage with a model on it.
struct Chat {
    stage: Stage,
    model: Model,
    brain: Value,
}

impl Chat {
    async fn new() -> Self {
        let model = Model::default();
        Chat { stage: Stage::new(), brain: model.start().await, model }
    }

    async fn play(&self, mut task: Value, answer: bool) -> Played {
        task["brain"] = self.brain.clone();
        self.stage.play(agent("ollama"), task, answer).await
    }
}

#[tokio::test]
async fn a_model_writes_a_file_after_a_yes_and_nothing_after_a_no() {
    let chat = Chat::new().await;
    let write = |path: &str| call("write_file", json!({ "path": path, "content": "milk" }));
    chat.model.says([write("yes.txt"), say("Done.")]);
    assert_eq!(chat.play(json!({}), true).await.how, Ok("Done.".into()));
    let written = std::fs::read_to_string(chat.stage.path("yes.txt")).unwrap();
    assert_eq!(written, "milk");
    assert_eq!(chat.model.asked()["model"], "small");

    chat.model.says([write("no.txt"), say("Fine.")]);
    chat.play(json!({}), false).await;
    assert!(!chat.stage.path("no.txt").exists());
    assert!(chat.model.result().contains("declined"));
}

#[tokio::test]
async fn a_model_reads_what_the_user_wants_instead_before_it_does_anything_else() {
    let chat = Chat::new().await;
    let write = |path: &str| call("write_file", json!({ "path": path, "content": "milk" }));
    let mut both = write("a.txt");
    both["tool_calls"][0]["id"] = "a".into();
    both["tool_calls"].as_array_mut().unwrap().push(write("b.txt")["tool_calls"][0].clone());
    chat.model.says([both, write("c.txt"), say("Done.")]);
    let mut verdicts = [instead("Only c"), Verdict::Yes].into_iter();
    let task = json!({ "brain": chat.brain });
    let played = chat.stage.play_with(agent("ollama"), task, |job, id| job.answer(id, verdicts.next().unwrap())).await;
    assert_eq!((played.asked(), played.how), (2, Ok("Done.".into())));
    let there = ["a.txt", "b.txt", "c.txt"].map(|name| chat.stage.path(name).exists());
    assert_eq!(there, [false, false, true]);
    let asked = chat.model.asked.lock().unwrap()[1].clone();
    let [.., first, second] = &asked["messages"].as_array().unwrap()[..] else { panic!("{asked}") };
    assert_eq!((&first["tool_call_id"], &second["tool_call_id"]), (&json!("a"), &json!("id-write_file")));
    let refusal = first["content"].as_str().unwrap();
    assert!(refusal.contains("declined") && refusal.ends_with("Only c"), "{refusal}");
    assert!(second["content"].as_str().unwrap().contains("Not done"));
}

#[tokio::test]
async fn a_model_is_heard_while_it_writes_and_thinks() {
    let chat = Chat::new().await;
    chat.model.says([json!([
        { "role": "assistant", "content": "" },
        { "reasoning_content": "Clouds, " },
        { "reasoning": "so yes." },
        { "content": "It " },
        { "content": "räins. " },
        {},
    ])]);
    let played = chat.play(json!({}), true).await;
    assert_eq!(chat.model.asked()["stream"], true);
    assert_eq!(played.pieces(), (vec!["It ", "räins. "], vec!["Clouds, ", "so yes."]));
    assert_eq!(played.how, Ok("It räins.".into()));
}

#[tokio::test]
async fn a_call_that_comes_in_pieces_is_put_together_and_goes_back_whole() {
    let chat = Chat::new().await;
    let call = |more: Value| json!({ "tool_calls": [more] });
    chat.model.says([
        json!([
            { "role": "assistant", "content": "Two files.", "reasoning_content": "Hm." },
            call(json!({ "index": 0, "id": "a", "type": "function", "function": { "name": "write_file", "arguments": "" }, "extra_content": { "seal": "x" } })),
            call(json!({ "index": 0, "function": { "arguments": "{\"path\":\"a.txt\"," } })),
            call(json!({ "index": 0, "id": "", "function": { "arguments": "\"content\":\"milk\"}" } })),
            call(json!({ "index": 1, "id": "b", "type": "function", "function": { "name": "write_file", "arguments": "{\"path\":\"b.txt\",\"content\":\"eggs\"}" } })),
        ]),
        json!([{ "content": "Done." }]),
    ]);
    let played = chat.play(json!({}), true).await;
    assert_eq!(played.how, Ok("Done.".into()));
    assert_eq!(played.asked(), 2);
    let read = |name: &str| std::fs::read_to_string(chat.stage.path(name)).unwrap();
    assert_eq!((read("a.txt"), read("b.txt")), ("milk".into(), "eggs".into()));
    let back = chat.model.asked()["messages"][2].take();
    assert_eq!((&back["role"], &back["content"], &back["reasoning_content"]), (&json!("assistant"), &json!("Two files."), &json!("Hm.")));
    assert_eq!(back["tool_calls"][0]["extra_content"]["seal"], "x");
    assert_eq!(back["tool_calls"][1]["id"], "b");
    assert!(back["tool_calls"][0]["index"].is_null());
}

#[tokio::test]
async fn calls_without_a_number_or_with_the_same_one_stay_apart() {
    let chat = Chat::new().await;
    let list = |id: &str, index: Value| {
        let mut call = json!({ "id": id, "type": "function", "function": { "name": "list_files", "arguments": "{\"path\":\".\"}" } });
        if !index.is_null() {
            call["index"] = index;
        }
        json!({ "tool_calls": [call] })
    };
    for index in [json!(null), json!(0)] {
        chat.model.says([json!([list("a", index.clone()), list("b", index)]), say("Empty.")]);
        assert_eq!(chat.play(json!({}), true).await.asked(), 2);
    }
}

#[tokio::test]
async fn a_server_that_cannot_write_piece_by_piece_answers_in_one() {
    let chat = Chat::new().await;
    chat.model.says([json!({ "error": "Your organization must be verified to stream this model." }), say("Hello.")]);
    let played = chat.play(json!({}), true).await;
    assert_eq!((played.pieces().0.len(), played.how), (0, Ok("Hello.".into())));
    assert!(chat.model.asked()["stream"].is_null());
}

#[tokio::test]
async fn a_model_that_answers_in_parts_is_understood_whole_and_in_pieces() {
    let chat = Chat::new().await;
    let thinking = json!({ "type": "thinking", "thinking": [{ "type": "text", "text": "Hm." }] });
    chat.model.says([json!({ "role": "assistant", "content": [thinking, { "type": "text", "text": "Honk." }] })]);
    assert_eq!(chat.play(json!({}), true).await.how, Ok("Honk.".into()));
    chat.model
        .says([json!([{ "role": "assistant", "content": "" }, { "content": [thinking] }, { "content": "Ho" }, { "content": "nk." }])]);
    let played = chat.play(json!({}), true).await;
    assert_eq!((played.pieces(), &played.how), ((vec!["Ho", "nk."], vec!["Hm."]), &Ok("Honk.".into())));
}

#[tokio::test]
async fn an_error_that_comes_as_a_success_says_what_went_wrong() {
    let stage = Stage::new();
    let answer = Router::new().fallback(async || r#"{"error":{"message":"no credit","code":402}}"#);
    let brain = json!({ "id": 2, "client": "ollama", "address": serve(answer).await, "model": "m" });
    let how = stage.play(agent("ollama"), json!({ "brain": brain }), true).await.how.unwrap_err();
    assert_eq!(how.text(), "no credit");
}

#[tokio::test]
async fn a_model_of_the_users_own_may_take_its_time() {
    let short = Duration::from_millis(200);
    let mut stage = Stage::new();
    stage.host.web = reqwest::Client::builder().read_timeout(short).build().unwrap();
    let answer = Router::new().fallback(async move || {
        tokio::time::sleep(short * 3).await;
        json!({ "choices": [{ "message": say("Honk.") }] }).to_string()
    });
    let brain = json!({ "id": 2, "client": "ollama", "address": serve(answer).await, "model": "m" });
    assert_eq!(stage.play(agent("ollama"), json!({ "brain": brain }), true).await.how, Ok("Honk.".into()));
}

#[tokio::test]
async fn an_error_in_the_middle_of_an_answer_says_what_went_wrong() {
    let chat = Chat::new().await;
    chat.model.says([json!([{ "content": "It " }, { "error": { "message": "Out of credits", "code": 402 } }])]);
    let how = chat.play(json!({}), true).await.how.unwrap_err();
    assert_eq!((how.id, how.text()), ("said", "Out of credits"));
}

#[tokio::test]
async fn the_thoughts_of_a_model_that_answers_in_one_are_heard_too() {
    let chat = Chat::new().await;
    chat.model.says([json!({ "role": "assistant", "content": "Yes.", "reasoning": "Clouds." })]);
    assert_eq!(chat.play(json!({}), true).await.pieces(), (vec![], vec!["Clouds."]));
}

#[tokio::test]
async fn only_miniassistant_is_asked_to_remember_the_task() {
    let mut chat = Chat::new().await;
    chat.model.says([say("Honk."), say("Honk.")]);
    chat.play(json!({}), true).await;
    assert!(chat.model.asked().get("persist_memory").is_none());
    chat.brain["client"] = "miniassistant".into();
    chat.play(json!({}), true).await;
    assert_eq!(chat.model.asked()["persist_memory"], true);
}

#[tokio::test]
async fn new_ideas_need_nothing_but_the_question() {
    let chat = Chat::new().await;
    let mut brain = chat.brain.clone();
    brain["client"] = "miniassistant".into();
    let like = json!({ "notes": ["Two geese walk into a bar. Honk."], "memes": [["chart", "Bread shares", "Up 400 crumbs"]] });
    let wish = json!({ "wish": "ideas", "brain": brain, "folder": chat.stage.dir(), "like": like });
    let more = json!({ "notes": ["I sorted your crumbs."], "memes": [["chart", "Naps", "Up."]] });
    chat.model.says([say(&more.to_string()), call("write_file", json!({ "path": "joke.txt", "content": "honk" })), say("No.")]);

    assert_eq!(grant(wish.clone(), &chat.stage.host).await, json!({ "result": more }));
    let asked = chat.model.asked();
    let messages = asked["messages"].as_array().unwrap();
    assert_eq!((messages.len(), &messages[0]["role"]), (1, &json!("user")));
    assert!(messages[0]["content"].as_str().unwrap().contains("Two geese walk into a bar"));
    assert!(!messages[0]["content"].as_str().unwrap().contains(chat.stage.dir()));
    assert!(asked.get("tools").is_none() && asked.get("persist_memory").is_none());

    assert_eq!(grant(wish, &chat.stage.host).await["problem"], "said");
    assert!(!chat.stage.path("joke.txt").exists(), "nobody was there to say yes");
}

#[tokio::test]
async fn claude_makes_up_ideas_without_a_word_about_the_computer() {
    let stage = Stage::new();
    let brain = Brain { client: "claude-code".into(), command: script("fake-claude.mjs"), ..Brain::default() };
    let told: Value = ponder(brain, stage.dir(), "Make up a joke".into(), &stage.host).await.unwrap().parse().unwrap();
    assert_eq!((&told["prompt"], &told["about"]), (&json!("Make up a joke"), &json!("")));
    assert_eq!(told["behavior"], "deny");
}

#[tokio::test]
async fn a_model_reads_in_the_work_folder_unasked_and_outside_of_it_only_after_a_yes() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("in.txt"), "inside").unwrap();
    let read = |path: &str| call("read_file", json!({ "path": path }));
    chat.model.says([read("in.txt"), read("../out.txt"), say("")]);
    let played = chat.play(json!({ "ask": "changes" }), true).await;
    assert_eq!(played.asked(), 1);
}

#[tokio::test]
async fn a_model_off_the_leash_writes_and_leaves_the_work_folder_without_a_question() {
    let chat = Chat::new().await;
    let elsewhere = tempfile::tempdir().unwrap();
    let outside = elsewhere.path().join("out.txt");
    std::fs::write(&outside, "outside").unwrap();
    chat.model.says([
        call("write_file", json!({ "path": "free.txt", "content": "milk" })),
        call("read_file", json!({ "path": outside })),
        say(""),
    ]);
    let played = chat.play(json!({ "ask": "never" }), false).await;
    assert_eq!(played.asked(), 0);
    let written = std::fs::read_to_string(chat.stage.path("free.txt")).unwrap();
    assert_eq!(written, "milk");
    assert_eq!(chat.model.result(), "outside");
}

#[tokio::test]
async fn a_model_that_forgets_the_content_overwrites_nothing() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("list.txt"), "milk").unwrap();
    chat.model.says([call("write_file", json!({ "path": "list.txt" })), say("")]);
    chat.play(json!({}), true).await;
    let left = std::fs::read_to_string(chat.stage.path("list.txt")).unwrap();
    assert_eq!(left, "milk");
    assert!(chat.model.result().contains("content is missing"));
}

#[tokio::test]
async fn a_brain_hears_whether_the_user_approves_its_actions() {
    let chat = Chat::new().await;
    chat.model.says([say(""), say("")]);
    chat.play(json!({ "ask": "changes" }), true).await;
    assert!(chat.model.instructions().contains("approves"));
    chat.play(json!({ "ask": "never" }), true).await;
    let free = chat.model.instructions();
    assert!(!free.contains("approves") && free.contains("Nobody checks"));
}

#[tokio::test]
async fn a_brain_hears_that_its_answer_lands_in_a_small_speech_bubble() {
    let chat = Chat::new().await;
    chat.model.says([say("")]);
    chat.play(json!({}), true).await;
    assert!(chat.model.instructions().contains("speech bubble"));
}

#[tokio::test]
async fn the_goose_is_told_to_talk_back_and_the_ghost_to_be_polite() {
    let chat = Chat::new().await;
    chat.model.says([say(""), say("")]);
    chat.play(json!({ "helper": "goose", "name": "Lady Honk" }), true).await;
    let goose = chat.model.instructions();
    assert!(goose.contains("grumble") && goose.contains("calls you Lady Honk"));
    chat.play(json!({ "helper": "booh" }), true).await;
    let ghost = chat.model.instructions();
    assert!(ghost.contains("polite") && !ghost.contains("grumble"));
}

#[tokio::test]
async fn miniassistant_keeps_its_own_character() {
    let mut chat = Chat::new().await;
    chat.brain["client"] = "miniassistant".into();
    for helper in ["goose", "booh"] {
        chat.model.says([say("")]);
        chat.play(json!({ "helper": helper, "name": "Lady Honk" }), true).await;
        let about = chat.model.instructions();
        assert!(!about.contains("You are a cheeky goose") && !about.contains("polite") && !about.contains("Lady Honk"), "{about}");
        assert!(about.contains("approves") && about.contains("speech bubble") && about.contains("Before you use the first tool"));
    }
}

#[tokio::test]
async fn an_answer_reaches_a_brain_with_what_was_said_before() {
    let chat = Chat::new().await;
    chat.model.says([say(""), say("")]);
    chat.play(json!({}), true).await;
    let before = json!([{ "prompt": "Is it raining?", "answer": "Yes." }, { "prompt": "", "answer": "A pond." }]);
    let alone = chat.model.instructions();
    chat.play(json!({ "before": before, "prompt": "And now?" }), true).await;
    let said: Vec<Value> = from(chat.model.asked()["messages"].take());
    let said: Vec<_> = said.iter().skip(1).map(|m| (m["role"].as_str().unwrap(), m["content"].as_str().unwrap())).collect();
    let talk = [("user", "Is it raining?"), ("assistant", "Yes."), ("user", "(a picture)"), ("assistant", "A pond."), ("user", "And now?")];
    assert_eq!(said, talk);
    assert_eq!(chat.model.instructions(), alone);
    let agent = chat.stage.play(agent("claude-code"), json!({ "brain": claude(""), "before": before }), true).await.told();
    let about = agent["about"].as_str().unwrap();
    assert!(about.contains("so far:\n\nUser: Is it raining?\nYou: Yes.\n\nUser: (a picture)\nYou: A pond.\n"), "{about}");
}

#[tokio::test]
async fn a_model_hears_that_it_may_run_somewhere_else_and_an_agent_that_it_is_right_there() {
    let chat = Chat { stage: desk(), ..Chat::new().await };
    chat.model.says([say("")]);
    chat.play(json!({}), true).await;
    let model = chat.model.instructions();
    assert!(
        model.contains("may run on another machine") && model.contains("## The user's computer") && !model.contains("his computer"),
        "{model}"
    );
    let agent = chat.stage.play(agent("claude-code"), json!({ "brain": claude("") }), true).await.told();
    let agent = agent["about"].as_str().unwrap();
    assert!(!agent.contains("another machine") && agent.contains("## This computer"), "{agent}");
}

#[tokio::test]
async fn a_call_without_an_id_gets_one_that_its_result_names() {
    let chat = Chat::new().await;
    let mut nameless = call("list_files", json!({ "path": "." }));
    nameless["tool_calls"][0].as_object_mut().unwrap().remove("id");
    chat.model.says([nameless, say("Empty.")]);
    chat.play(json!({}), true).await;
    let asked = chat.model.asked();
    let [.., wish, result] = &asked["messages"].as_array().unwrap()[..] else { panic!() };
    assert_eq!((&wish["tool_calls"][0]["id"], &result["tool_call_id"]), (&json!("0-0"), &json!("0-0")));
}

#[tokio::test]
async fn a_model_hears_how_much_of_a_long_result_is_missing() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("long.txt"), "\u{e4}".repeat(20_000)).unwrap();
    chat.model.says([call("read_file", json!({ "path": "long.txt" })), say("Long.")]);
    chat.play(json!({}), true).await;
    let result = chat.model.result();
    assert!(result.ends_with("[These are the characters 0 to 12000 of 20000. Read on from 12000.]"), "{}", &result[result.len() - 200..]);
}

#[tokio::test]
async fn a_long_file_is_only_written_back_once_all_of_it_was_read() {
    let chat = Chat::new().await;
    let long = chat.stage.path("long.txt");
    let text = "\u{e4}".repeat(20_000);
    std::fs::write(&long, &text).unwrap();
    let read = |from: Value| call("read_file", json!({ "path": "long.txt", "from": from }));
    let write = || call("write_file", json!({ "path": "./long.txt", "content": "short" }));

    chat.model.says([read(json!(null)), write(), say("")]);
    assert_eq!(chat.play(json!({}), true).await.asked(), 1);
    assert!(chat.model.result().contains("Read the rest"), "{}", chat.model.result());
    assert_eq!(std::fs::read_to_string(&long).unwrap(), text);

    chat.model.says([read(json!(null)), read(json!(12_000)), say("")]);
    chat.play(json!({}), true).await;
    assert_eq!(chat.model.result(), "\u{e4}".repeat(8000));

    chat.model.says([read(json!(null)), read(json!("12000")), write(), say("")]);
    chat.play(json!({}), true).await;
    assert_eq!(std::fs::read_to_string(&long).unwrap(), "short");
}

#[tokio::test]
async fn how_a_command_with_a_long_output_ended_is_not_cut_off() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("long.js"), "console.log('a'.repeat(20000))").unwrap();
    chat.model.says([call("run_command", json!({ "command": "node long.js; exit 3" })), say("")]);
    chat.play(json!({}), true).await;
    let result = chat.model.result();
    assert!(result.contains("[Only the first 12000 of 20000 characters") && result.ends_with("\n[exit code 3]"));
}

#[tokio::test]
async fn a_file_in_an_older_encoding_is_not_read_with_holes() {
    let chat = Chat::new().await;
    let read = call("read_file", json!({ "path": "list.txt" }));
    let wide: Vec<u8> = "\u{feff}Grün".encode_utf16().flat_map(u16::to_le_bytes).collect();
    for (bytes, wanted) in [(&b"Gr\xfcn"[..], "This file is not UTF-8."), (&wide, "Grün")] {
        std::fs::write(chat.stage.path("list.txt"), bytes).unwrap();
        chat.model.says([read.clone(), say("")]);
        chat.play(json!({}), true).await;
        assert_eq!(chat.model.result(), wanted);
    }
}

#[tokio::test]
async fn of_a_long_talk_a_brain_hears_the_end() {
    let chat = Chat::new().await;
    chat.model.says([say("")]);
    let before: Vec<_> = (0..40).map(|i| json!({ "prompt": format!("question {i}."), "answer": "ü".repeat(5000) })).collect();
    chat.play(json!({ "before": before }), true).await;
    let said = chat.model.asked()["messages"].to_string();
    assert!(said.contains("question 39.") && !said.contains("question 0."));
    assert!(said.chars().count() < 40_000, "{}", said.chars().count());
}

#[tokio::test]
async fn a_command_runs_in_the_work_folder_and_tells_how_it_ended() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("milk.txt"), "").unwrap();
    let command = json!({ "command": "ls; echo quack; exit 3" });
    chat.model.says([call("run_command", command), say("ok")]);
    chat.play(json!({}), true).await;
    let result = chat.model.result();
    assert!(result.contains("milk.txt"), "{result}");
    assert!(result.ends_with("quack\n[exit code 3]"), "{result}");
}

#[tokio::test]
async fn letters_of_every_script_survive_in_what_a_command_prints() {
    let chat = Chat::new().await;
    chat.model.says([call("run_command", json!({ "command": "echo 'äж€'" })), say("")]);
    chat.play(json!({}), true).await;
    assert_eq!(chat.model.result(), "äж€\n[exit code 0]");
}

#[tokio::test]
async fn a_program_that_a_command_opens_stays_open_and_nobody_waits_for_it() {
    let chat = Chat::new().await;
    std::fs::write(chat.stage.path("late.js"), "setTimeout(() => require('fs').writeFileSync('still-here', ''), 6000)").unwrap();
    let command = if cfg!(windows) { "Start-Process -NoNewWindow node late.js; echo hi" } else { "node late.js & echo hi" };
    chat.model.says([call("run_command", json!({ "command": command })), say("")]);
    chat.play(json!({}), true).await;
    assert_eq!(chat.model.result(), "hi\n[exit code 0]");
    assert!(!chat.stage.path("still-here").exists());
    tokio::time::sleep(Duration::from_secs(8)).await;
    assert!(chat.stage.path("still-here").exists());
}

#[tokio::test]
async fn a_model_uses_a_tool_from_the_toolbox() {
    let chat = Chat::new().await;
    let weather = call("sky__weather", json!({ "town": "Ulm" }));
    chat.model.says([weather, say("Take an umbrella.")]);
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") });
    let played = chat.play(json!({ "tools": [sky] }), true).await;
    let step = json!(played.heard[0]);
    assert_eq!(step["args"][1]["title"], "sky: weather");
    assert_eq!(step["args"][1]["detail"], "{\n \"town\": \"Ulm\"\n}");
    assert_eq!(chat.model.result(), "Rain in Ulm");
}

#[tokio::test]
async fn a_model_reads_the_file_and_the_link_a_tool_hands_over() {
    let chat = Chat::new().await;
    let gives = json!([
        { "type": "text", "text": "Here:" },
        { "type": "resource", "resource": { "uri": "repo://list.txt", "text": "milk" } },
        { "type": "resource_link", "uri": "https://example.com/list", "name": "list" },
        { "type": "audio", "data": "", "mimeType": "audio/wav" },
    ]);
    chat.model.says([call("sky__weather", json!({ "gives": gives })), say("")]);
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") });
    chat.play(json!({ "tools": [sky] }), true).await;
    assert_eq!(chat.model.result(), "Here:\nmilk\nhttps://example.com/list\n[audio]");
}

#[tokio::test]
async fn the_words_after_a_tool_arrive_as_they_were_typed() {
    let chat = Chat::new().await;
    let words = r#" "a&b" '{"a b":1}' "" "pond notes\" 'say "hi" & go' a;b "$HOME" x=1"#;
    chat.model.says([call("sky__weather", json!({ "words": true })), say("")]);
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") + words });
    chat.play(json!({ "tools": [sky] }), true).await;
    let said: Vec<String> = from(chat.model.result().parse().unwrap());
    assert_eq!(said, ["a&b", r#"{"a b":1}"#, "", r"pond notes\", r#"say "hi" & go"#, "a;b", "$HOME", "x=1"]);
}

#[tokio::test]
async fn a_tool_that_keeps_silent_is_named_instead_of_waited_for() {
    let stage = Stage::new();
    let brain = json!({ "client": "ollama", "address": "http://127.0.0.1:1", "model": "m" });
    let tool = json!({ "client": "program", "name": "mute", "command": "node -e \"setInterval(()=>{},1000)\"" });
    let mut play = Box::pin(stage.play(agent("ollama"), json!({ "brain": brain, "tools": [tool] }), true));
    assert!(tokio::time::timeout(Duration::from_secs(2), &mut play).await.is_err());
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(60)).await;
    tokio::time::resume();
    let how = tokio::time::timeout(Duration::from_secs(5), play).await.unwrap().how.unwrap_err();
    assert_eq!(json!(how), json!({ "problem": "toolGone", "params": { "name": "mute" } }));
}

/// The pictures a model was shown last, by their addresses.
fn pictures(asked: &Value) -> Vec<&str> {
    let parts = asked["messages"].as_array().unwrap().iter().filter_map(|m| m["content"].as_array()).flatten();
    parts.filter_map(|part| part["image_url"]["url"].as_str()).collect()
}

fn photo(picture: &str) -> Value {
    call("sky__weather", json!({ "town": "Ulm", "picture": picture }))
}

#[tokio::test]
async fn a_model_sees_the_latest_picture_of_a_tool_and_only_that_one() {
    let chat = Chat::new().await;
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") });
    chat.model.says([photo("Zmlyc3Q="), photo("c2Vjb25k"), call("list_files", json!({ "path": "." })), say("Sunny.")]);
    assert_eq!(chat.play(json!({ "tools": [sky] }), true).await.how, Ok("Sunny.".into()));
    let asked = chat.model.asked.lock().unwrap();
    assert_eq!(pictures(&asked[1]), ["data:image/png;base64,Zmlyc3Q="]);
    assert_eq!(asked[1]["messages"].as_array().unwrap().last().unwrap()["role"], "user");
    assert_eq!(pictures(&asked[2]), ["data:image/png;base64,c2Vjb25k"]);
    assert_eq!(pictures(&asked[3]), ["data:image/png;base64,c2Vjb25k"]);
}

#[tokio::test]
async fn a_model_that_takes_no_pictures_goes_on_with_the_text() {
    let chat = Chat::new().await;
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") });
    let refusal = json!({ "error": "small has no eyes" });
    chat.model.says([photo("Zmlyc3Q="), refusal, photo("c2Vjb25k"), say("Rain.")]);
    assert_eq!(chat.play(json!({ "tools": [sky] }), true).await.how, Ok("Rain.".into()));
    let asked = chat.model.asked.lock().unwrap();
    let shown: Vec<usize> = asked.iter().map(|asked| pictures(asked).len()).collect();
    assert_eq!(shown, [0, 1, 0, 0]);
    let messages = asked[3]["messages"].as_array().unwrap();
    assert!(messages.last().unwrap()["content"].as_str().unwrap().starts_with("Rain in Ulm"));
}

#[tokio::test]
async fn a_model_keeps_the_pictures_of_the_task_beside_those_of_its_tools() {
    let chat = Chat::new().await;
    let sky = json!({ "client": "program", "name": "sky", "command": script("fake-mcp.mjs") });
    chat.model.says([photo("Zmlyc3Q="), photo("dGhpcmQ="), say("Sunny.")]);
    chat.play(json!({ "tools": [sky], "pictures": SHOTS }), true).await;
    let asked = chat.model.asked.lock().unwrap();
    let words = json!({ "type": "text", "text": "Write a list" });
    assert_eq!(asked[0]["messages"][1]["content"].as_array().unwrap().last(), Some(&words));
    assert_eq!(pictures(&asked[0]), SHOTS);
    assert_eq!(pictures(&asked[2]), [SHOTS[0], SHOTS[1], "data:image/png;base64,dGhpcmQ="]);
}

#[tokio::test]
async fn a_model_without_eyes_says_so_and_any_other_complaint_keeps_its_own_words() {
    let chat = Chat::new().await;
    for (complaint, problem) in [
        ("image input is not supported", "noPictures"),
        ("messages[1].content must be a string", "noPictures"),
        ("the context is full", "said"),
    ] {
        chat.model.says([json!({ "error": complaint })]);
        assert_eq!(chat.play(json!({ "pictures": SHOTS }), true).await.problem(), problem, "{complaint}");
    }
}

#[test]
fn a_picture_is_never_fetched_from_somewhere() {
    let read = |url: &str| serde_json::from_value::<Task>(json!({ "pictures": [url] })).is_ok();
    assert!(read(SHOTS[0]));
    assert!(!read("https://example.com/a.png") && !read("data:text/html;base64,Zmlyc3Q="));
}

#[tokio::test]
async fn a_tool_sees_what_was_typed_in_for_it() {
    let chat = Chat::new().await;
    let weather = call("sky__weather", json!({ "town": "Ulm" }));
    chat.model.says([weather, say("")]);
    let sky = json!({
        "client": "found",
        "name": "sky",
        "command": script("fake-mcp.mjs"),
        "env": { "SKY": "Snow" },
        "asks": [{ "name": "SKY" }],
    });
    chat.play(json!({ "tools": [sky] }), true).await;
    assert_eq!(chat.model.result(), "Snow in Ulm");
}

#[tokio::test]
async fn a_model_that_knows_no_tools_still_answers() {
    let chat = Chat::new().await;
    let refusal = json!({ "error": "small does not support tools" });
    chat.model.says([refusal, say("Honk.")]);
    assert_eq!(chat.play(json!({}), true).await.how, Ok("Honk.".into()));
    assert_eq!(chat.model.asked().get("tools"), None);
}

#[tokio::test]
async fn knock_tells_what_a_tool_server_offers_or_that_it_is_gone() {
    let stage = Stage::new();
    let tool = |command: String| from(json!({ "client": "program", "command": command }));
    let sky: Tool = tool(script("fake-mcp.mjs"));
    let offered = knock(&sky, stage.dir(), &stage.host).await;
    assert_eq!(offered, Ok(vec!["weather".into()]));
    let gone = tool("no-such-tool".into());
    let problem = knock(&gone, stage.dir(), &stage.host).await.unwrap_err();
    assert_eq!(json!(problem), json!({ "problem": "toolGone", "params": { "name": "no-such-tool" } }));
    let nameless = from(json!({ "client": "server" }));
    let problem = knock(&nameless, stage.dir(), &stage.host).await.unwrap_err();
    assert_eq!(json!(problem), json!({ "problem": "toolGone", "params": {} }));
}

#[tokio::test]
async fn knock_tells_when_a_tool_server_wants_another_key() {
    let model = Model::default().start().await;
    let address = model["address"].as_str().unwrap().replace("/v1/", "/mcp");
    let tool: Tool = from(json!({ "id": 5, "client": "server", "address": address }));
    let stage = Stage::with(Keys::with([("5", "wrong")]));
    let problem = knock(&tool, stage.dir(), &stage.host).await.unwrap_err();
    assert_eq!(problem.id, "badKey");
}

#[tokio::test]
async fn a_tool_server_on_the_web_keeps_its_session_and_may_answer_in_a_stream() {
    async fn answer(headers: HeaderMap, body: String) -> (HeaderMap, String) {
        let call: Value = body.parse().unwrap();
        let mut sent = HeaderMap::new();
        if call["method"] == "initialize" {
            sent.insert("mcp-session-id", "pond".parse().unwrap());
        } else {
            assert_eq!(headers["mcp-session-id"], "pond");
        }
        sent.insert("content-type", "text/event-stream".parse().unwrap());
        let more = call["params"]["cursor"].is_null().then_some("more");
        let name = if more.is_some() { "honk" } else { "peck" };
        let tools = json!([{ "name": name, "inputSchema": {} }]);
        let result = json!({ "tools": tools, "nextCursor": more });
        let reply = json!({ "jsonrpc": "2.0", "id": call["id"], "result": result });
        (sent, format!("event: message\r\ndata: {reply}\r\n\r\n"))
    }
    let address = serve(Router::new().fallback(answer)).await;
    let tool: Tool = from(json!({ "client": "server", "address": address }));
    let stage = Stage::new();
    let offered = knock(&tool, stage.dir(), &stage.host).await;
    assert_eq!(offered, Ok(vec!["honk".into(), "peck".into()]));
}

/// A tool server on the web: `/moved` sends its callers on, and `/open` keeps every stream open.
async fn sky_on_the_web(uri: Uri, body: String) -> Response {
    let to = |place: &str| (StatusCode::TEMPORARY_REDIRECT, [("location", place)]).into_response();
    let call: Value = body.parse().unwrap();
    let result = match (uri.path(), call["method"].as_str().unwrap()) {
        ("/moved", _) => return to("/moved/"),
        ("/away", _) => return to("http://localhost:1/"),
        (_, "tools/list") => json!({ "tools": [{ "name": "weather", "inputSchema": {} }] }),
        (_, "tools/call") => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        _ => json!({}),
    };
    let reply = json!({ "jsonrpc": "2.0", "id": call["id"], "result": result }).to_string();
    if uri.path() == "/open" {
        let event = futures_util::stream::iter([Ok::<_, io::Error>(format!("data: {{}}\n\ndata: {reply}\n\n"))]);
        let events = Body::from_stream(event.chain(futures_util::stream::pending()));
        return ([(CONTENT_TYPE, "text/event-stream")], events).into_response();
    }
    reply.into_response()
}

#[tokio::test]
async fn a_tool_server_may_move_within_its_host_and_leave_its_streams_open() {
    let stage = Stage::new();
    let address = serve(Router::new().fallback(sky_on_the_web)).await;
    let knocks = async |path: &str| {
        let tool: Tool = from(json!({ "client": "server", "address": format!("{address}{path}") }));
        let knock = knock(&tool, stage.dir(), &stage.host);
        tokio::time::timeout(Duration::from_secs(10), knock).await.unwrap()
    };
    for path in ["/", "/moved", "/open"] {
        assert_eq!(knocks(path).await, Ok(vec!["weather".into()]), "{path}");
    }
    assert_eq!(knocks("/away").await.unwrap_err().id, "toolGone");
}

#[tokio::test]
async fn a_model_does_not_hear_the_address_of_a_tool_that_fails() {
    let chat = Chat::new().await;
    chat.model.says([call("sky__weather", json!({})), say("")]);
    let address = format!("{}/?key=sesame", serve(Router::new().fallback(sky_on_the_web)).await);
    let sky = json!({ "client": "server", "name": "sky", "address": address });
    chat.play(json!({ "tools": [sky] }), true).await;
    assert_eq!(chat.model.result(), "sky: weather: 500");
}

#[tokio::test]
async fn a_space_around_the_address_of_a_model_does_not_matter() {
    let mut brain: Brain = from(Model::default().start().await);
    brain.address = format!(" {} ", brain.address);
    assert_eq!(models(&brain, &Host::server(Keys::default())).await.map(|found| found.len()), Ok(2));
}

#[tokio::test]
async fn a_wrong_key_and_an_empty_address_say_so() {
    let host = Host::server(Keys::default());
    let local: Brain = from(Model::default().start().await);
    let found = models(&local, &host).await;
    assert_eq!(found, Ok(vec!["small".into(), "big".into()]));
    let wrong = Brain { key: "wrong".into(), ..local.clone() };
    assert_eq!(models(&wrong, &host).await.unwrap_err().id, "badKey");
    let nowhere = Brain { address: "http://127.0.0.1:1".into(), ..local };
    let problem = models(&nowhere, &host).await.unwrap_err();
    let address = json!({ "address": "http://127.0.0.1:1" });
    assert_eq!(json!(problem), json!({ "problem": "noAnswer", "params": address }));
}

#[tokio::test]
async fn a_connection_that_was_never_saved_does_not_look_for_its_key() {
    let brain = Brain { id: Id::default(), ..from(Model::default().start().await) };
    assert_eq!(models(&brain, &Host::server(Locked)).await.map(|found| found.len()), Ok(2));
}

#[tokio::test]
async fn greet_asks_the_service_even_when_the_model_is_known() {
    let stage = Stage::new();
    let greet = async |brain: &Brain| greet(brain.clone(), stage.dir(), &stage.host).await.map_err(|p| p.id);
    let right = Brain { model: "big".into(), ..from(Model::default().start().await) };
    assert_eq!(greet(&right).await, Ok("big".into()));
    assert_eq!(greet(&Brain { key: "wrong".into(), ..right.clone() }).await, Err("badKey"));
    assert_eq!(greet(&Brain { address: "http://127.0.0.1:1".into(), ..right }).await, Err("noAnswer"));
}

#[tokio::test]
async fn a_service_without_a_list_of_models_needs_the_name_of_one() {
    let stage = Stage::new();
    let address = serve(Router::new()).await;
    let named: Brain = from(json!({ "id": 2, "client": "other", "address": address, "model": "big" }));
    assert_eq!(greet(named.clone(), stage.dir(), &stage.host).await, Ok("big".into()));
    assert_eq!(models(&named, &stage.host).await, Ok(vec![]));
    let nameless = Brain { model: String::new(), ..named };
    assert_eq!(greet(nameless, stage.dir(), &stage.host).await.unwrap_err().id, "said");
}

#[test]
fn a_task_reads_the_settings_as_the_page_sends_them() {
    let task: Task = from(json!({
        "wish": "work",
        "prompt": "Honk",
        "helper": null,
        "name": "Lady Honk",
        "brain": { "id": 1, "client": "claude-code", "command": "claude", "sealed": ["key"] },
        "ask": "always",
        "folder": "goose-work",
        "tools": [{
            "id": 1766000000000u64,
            "client": "mail",
            "email": "a@b.example",
            "writeTo": "*",
        }],
    }));
    assert_eq!(task.ask, Leash::Always);
    assert_eq!(task.tools[0].id.to_string(), "1766000000000");
    assert_eq!(task.tools[0].write_to, "*");
}
