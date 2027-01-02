//! What somebody asked of her, from the first word in the panel to the answer.

use std::collections::VecDeque;
use std::{iter, mem};

use serde_json::Value;

use crate::figure::Act;
use crate::mind::kept;
use crate::news::Item;
use crate::settings::Settings;
use crate::shell::{Brain, Effect, Entry, Exchange, Feed, LetterView, PanelAct, PanelView, Parcel, Question, Quote, Round, Shot, Wish};
use crate::stage::Id;
use crate::world::{Play, World};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Ask,
    Lock,
    Work,
    Done,
}

/// How much a brain is told of the message somebody answers.
const QUOTED: usize = 2000;

/// A word back to a letter that has not arrived yet.
struct Note {
    id: Id,
    letter: Item,
    text: String,
}

#[derive(Default)]
struct Task {
    phase: Phase,
    talk: Option<f64>,
    /// The talk this task goes on with.
    earlier: Vec<Exchange>,
    wish: Wish,
    /// Written while she works, and no answer to a question.
    next: Option<Wish>,
    log: Vec<Entry>,
    /// What is being written, until it comes as a whole.
    draft: String,
    thoughts: String,
    /// The steps she wants to be allowed, by their ids and their places in the log. They are asked about one by one.
    confirm: VecDeque<(String, Option<usize>, Question)>,
    trusted: bool,
    refused: bool,
    result: String,
    failed: bool,
}

#[derive(Default)]
pub(crate) struct Tasks {
    /// Nobody is connected, so the tasks are only played.
    pub demo: bool,
    now: Option<Task>,
    /// Goes up with every task, so a demo knows when its own is over.
    round: Id,
    /// What was said to the last question of the demo.
    said: Option<bool>,
    /// A password was tried before.
    tried: bool,
    /// She has asked for the password without a task, and whoever closed that knows why nothing comes.
    begged: bool,
    /// The letter on show, and how far the word back has come.
    letter: Option<(Item, &'static str)>,
    /// Counts the notes that went back.
    sent: Id,
    notes: Vec<Note>,
    /// Somebody is writing an answer to it or to her.
    writes: bool,
    /// When the panel was shown last, and whether something was written since then.
    shown: f64,
    unseen: bool,
}

impl Tasks {
    pub fn new(demo: bool) -> Self {
        Self { demo, ..Self::default() }
    }
}

impl Wish {
    fn is_empty(&self) -> bool {
        self.text.is_empty() && self.pictures.is_empty() && self.files.is_empty()
    }
}

impl Task {
    fn exchange(&self, at: f64) -> Exchange {
        let told = self.log.iter().filter_map(|entry| if let Entry::Told { text } = entry { Some(&text[..]) } else { None });
        let words: Vec<_> = iter::once(&self.wish.text[..]).filter(|prompt| !prompt.is_empty()).chain(told).collect();
        Exchange {
            at,
            talk: self.talk,
            about: self.wish.about.clone(),
            prompt: words.join("\n"),
            pictures: small(&self.wish.pictures),
            files: names(&self.wish.files),
            answer: self.result.clone(),
            made: self.log.iter().filter_map(|entry| if let Entry::Picture(made) = entry { Some(made.clone()) } else { None }).collect(),
            failed: self.failed,
            ..Exchange::default()
        }
    }
}

/// What a brain is told about an earlier task. It can only find a picture again by its name.
fn round(exchange: &Exchange) -> Round {
    let made = exchange.made.iter().map(|made| format!("\n[You made the picture {}]", made.file));
    let answer = iter::once(exchange.answer.clone()).chain(made).collect();
    Round { prompt: told(exchange.about.as_ref(), &exchange.prompt), files: exchange.files.clone(), answer }
}

/// What a brain reads of a wish, first the message it answers.
fn told(about: Option<&Quote>, text: &str) -> String {
    let Some(Quote { from, own, text: message }) = about else { return text.into() };
    let whose = match from {
        Some(from) => format!("The user answers this message from {from}:"),
        None if *own => "The user comes back to their own words:".into(),
        None => "The user answers what you said here:".into(),
    };
    format!("{whose}\n{}\n{text}", cite(message)).trim_end().into()
}

fn cite(text: &str) -> String {
    let mut cut: String = text.chars().take(QUOTED).collect();
    if cut.len() < text.len() {
        cut.push('…');
    }
    cut.lines().map(|line| format!("> {line}\n")).collect()
}

fn small(pictures: &[Shot]) -> Vec<String> {
    pictures.iter().map(|picture| picture.small.clone()).collect()
}

fn names(files: &[Parcel]) -> Vec<String> {
    files.iter().map(|file| file.name.clone()).collect()
}

fn base(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn name_of(settings: &Settings) -> Option<String> {
    let brain = settings.brains.iter().find(|b| b["id"] == settings.brain)?;
    let own = brain["name"].as_str().filter(|n| !n.is_empty());
    own.or_else(|| known_as(brain["client"].as_str()?)).map(str::to_owned)
}

fn known_as(client: &str) -> Option<&'static str> {
    Some(match client {
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        "copilot-cli" => "Copilot",
        "gemini" | "google" => "Gemini",
        "amp" => "Amp",
        "antigravity" => "Antigravity",
        "cline" => "Cline",
        "cursor" => "Cursor",
        "goose" => "Goose",
        "hermes" => "Hermes",
        "kilocode" => "Kilo Code",
        "kimi" | "moonshot" => "Kimi",
        "vibe" => "Vibe",
        "openclaw" => "OpenClaw",
        "opencode" => "OpenCode",
        "openhands" => "OpenHands",
        "pi" => "Pi",
        "qwen" | "alibaba" => "Qwen",
        "anthropic" => "Claude",
        "deepseek" => "DeepSeek",
        "grok" => "Grok",
        "groq" => "Groq",
        "mistral" => "Mistral",
        "openai" => "OpenAI",
        "openrouter" => "OpenRouter",
        "perplexity" => "Perplexity",
        "zai" => "Z.ai",
        "anythingllm" => "AnythingLLM",
        "jan" => "Jan",
        "lmstudio" => "LM Studio",
        "localai" => "LocalAI",
        "miniassistant" => "Miniassistant",
        "ollama" => "Ollama",
        "openwebui" => "Open WebUI",
        "vllm" => "vLLM",
        _ => return None,
    })
}

/// The tool that sees or uses a window behind a name such as `mcp__knightsight__click` or
/// `knightsight: click`. Every kind of brain spells it in its own way.
fn sight(name: &str) -> Option<&'static str> {
    const TOOLS: [&str; 8] = ["windows", "look", "click", "scroll", "type", "key", "wait", "start"];
    let name = name.to_lowercase();
    let mut words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    words.retain(|word| !matches!(*word, "" | "mcp" | "tool" | "server"));
    let tool = match words[..] {
        ["knightsight", tool] | [tool, "knightsight"] => tool,
        _ => return None,
    };
    TOOLS.into_iter().find(|known| *known == tool)
}

/// How often a text that is being written shows its new words.
const EVERY: f64 = 100.;

impl World {
    /// Puts what an agent does into words. Known tools have a sentence, the others bring a title
    /// or show everything they were given.
    fn describe(&self, action: &Value) -> Question {
        let text = |v: &Value| v.as_str().map(str::to_owned);
        if let Some(tool) = action["tool"].as_str().or(action["title"].as_str()).and_then(sight) {
            let label = self.words.text(&format!("tool.knightsight.{tool}"), &[]);
            let said = text(&action["detail"]);
            let given = said.as_deref().and_then(|said| serde_json::from_str(said).ok());
            let input: Option<&Value> = given.as_ref().or(action.get("input"));
            let detail = input.map_or(said.clone(), |input| {
                let args = input["args"].as_array().into_iter().flatten().filter_map(Value::as_str);
                let program = input["program"].as_str().map(|program| [program].into_iter().chain(args).collect::<Vec<_>>().join(" "));
                program.or_else(|| ["text", "keys", "url"].into_iter().find_map(|key| text(&input[key])))
            });
            return Question { label, detail, ..Question::default() };
        }
        let other = |tool: &str| self.words.text("tool.other", &[("tool", tool)]);
        let Some(tool) = action["tool"].as_str().filter(|t| !t.is_empty()) else {
            let path = text(&action["path"]);
            let title = text(&action["title"]).filter(|t| !t.is_empty());
            let label = title.unwrap_or_else(|| other(base(path.as_deref().unwrap_or_default())));
            return Question { label, path, detail: text(&action["detail"]), note: None };
        };
        let input = &action["input"];
        let path = text(&input["file_path"]).or_else(|| text(&input["path"]));
        let known = format!("tool.{tool}");
        if tool == "other" || !self.words.known(&known) {
            return Question { label: other(tool), path, detail: serde_json::to_string_pretty(input).ok(), note: None };
        }
        let url = input["url"].as_str().unwrap_or_default();
        let host = url.split_once("://").map_or(url, |(_, rest)| rest).split('/').next().unwrap_or_default();
        let label = self.words.text(&known, &[("file", base(path.as_deref().unwrap_or_default())), ("url", host)]);
        let content = if tool == "Write" { text(&input["content"]) } else { None };
        let marked = |key: &str, mark: &str| -> Vec<String> {
            input[key].as_str().unwrap_or_default().lines().map(|line| format!("{mark} {line}")).collect()
        };
        let edit = [marked("old_string", "-"), marked("new_string", "+")].concat().join("\n");
        let edit = Some(edit).filter(|edit| !edit.is_empty());
        let rest = || ["pattern", "query", "url", "prompt"].into_iter().find_map(|key| text(&input[key]));
        let note = (tool == "Picture").then(|| self.text("charges"));
        Question { label, path, detail: text(&input["command"]).or(content).or(edit).or_else(rest), note }
    }

    /// Tells the shell what the panel shows.
    pub(crate) fn show_panel(&mut self) {
        let view = self.open.then(|| self.view());
        self.effects.push(Effect::Panel(view.map(Box::new)));
        (self.tasks.shown, self.tasks.unseen) = (self.now, false);
    }

    /// Shows what was written since the last time.
    pub(crate) fn show_words(&mut self) {
        if self.tasks.unseen && self.now - self.tasks.shown >= EVERY {
            self.show_panel();
        }
    }

    /// A task is on its way, and closing the panel would end it.
    pub(crate) fn works(&self) -> bool {
        self.tasks.now.as_ref().is_some_and(|t| matches!(t.phase, Phase::Lock | Phase::Work))
    }

    pub(crate) fn has_letter(&self) -> bool {
        self.tasks.letter.is_some()
    }

    fn view(&self) -> PanelView {
        let idle = Task::default();
        let task = self.tasks.now.as_ref().unwrap_or(&idle);
        PanelView {
            phase: match task.phase {
                _ if self.tasks.letter.is_some() => "letter",
                Phase::Ask => "ask",
                Phase::Lock => "lock",
                Phase::Work => "work",
                Phase::Done => "done",
            },
            name: self.who.map(|who| self.settings.name(who).to_owned()).unwrap_or_default(),
            talk: task.talk,
            earlier: task.earlier.clone(),
            about: task.wish.about.clone(),
            prompt: task.wish.text.clone(),
            pictures: small(&task.wish.pictures),
            files: names(&task.wish.files),
            next: task.next.as_ref().map(|wish| Exchange {
                about: wish.about.clone(),
                prompt: wish.text.clone(),
                pictures: small(&wish.pictures),
                files: names(&wish.files),
                ..Exchange::default()
            }),
            log: task.log.clone(),
            draft: task.draft.trim().into(),
            thoughts: task.thoughts.trim().into(),
            confirm: task.confirm.front().map(|(_, _, question)| question.clone()),
            result: task.result.clone(),
            failed: task.failed,
            demo: self.tasks.demo,
            wrong_password: self.tasks.tried,
            letter: self.tasks.letter.as_ref().map(|(item, state)| item.view(state)),
        }
    }

    fn done(&mut self, end: &Value) {
        let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
        let Some(task) = self.tasks.now.as_ref().filter(|t| t.phase == Phase::Work) else { return };
        let problem = end["problem"].as_str();
        let result = match (problem, end["text"].as_str()) {
            (Some(problem), _) => {
                let name = name_of(&self.settings).unwrap_or_else(|| self.text("thatBrain"));
                let mut blanks: Vec<(String, String)> = end.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), text(v))).collect();
                blanks.push(("name".into(), name));
                let blanks: Vec<_> = blanks.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                self.words.text(&format!("problem.{problem}"), &blanks)
            }
            (None, Some(text)) if !text.is_empty() => text.to_owned(),
            _ => self.text(if task.refused { "leftIt" } else { "justDone" }),
        };
        let failed = problem.is_some();
        let task = self.tasks.now.as_mut().unwrap();
        let draft = mem::take(&mut task.draft);
        if failed && !draft.trim().is_empty() {
            task.log.push(Entry::Say { text: draft.trim().into() });
        }
        task.log.pop_if(|last| matches!(last, Entry::Say { text } if *text == result));
        // Not every agent reports the end of each step.
        for entry in &mut task.log {
            if let Entry::Step { status, .. } = entry
                && matches!(*status, "run" | "wait")
            {
                *status = if failed { "skip" } else { "ok" };
            }
        }
        (task.phase, task.result, task.failed) = (Phase::Done, result, failed);
        task.confirm.clear();
        let mut exchange = task.exchange(self.moment.unix);
        exchange.made.iter_mut().for_each(|made| made.url.clear());
        self.effects.push(Effect::Remember(exchange));
        self.act(if failed { Act::Idle } else { Act::Honk }, Some(700.));
        if failed {
            self.sound("fail");
        } else {
            self.chime();
        }
        self.show_panel();
    }

    fn step(&mut self, id: &str) -> Option<&mut Entry> {
        self.tasks.now.as_mut()?.log.iter_mut().find(|e| matches!(e, Entry::Step { id: known, .. } if known == id))
    }

    fn answer(&mut self, ok: bool) {
        let Some(task) = &mut self.tasks.now else { return };
        let Some((id, step, _)) = task.confirm.pop_front() else { return };
        if let Some(Entry::Step { status, .. }) = step.and_then(|i| task.log.get_mut(i)) {
            *status = if ok { "run" } else { "skip" };
        }
        task.refused = !ok;
        let (more, trusted) = (!task.confirm.is_empty(), task.trusted);
        self.reply(id, ok, None);
        if more && trusted {
            return self.answer(true);
        }
        self.ask_on();
        self.show_panel();
    }

    fn reply(&mut self, id: String, ok: bool, instead: Option<String>) {
        if self.tasks.demo { self.tasks.said = Some(ok) } else { self.effects.push(Effect::Answer { id, ok, instead }) }
    }

    /// Turns to the next question, if one waits.
    fn ask_on(&mut self) {
        if self.tasks.now.as_ref().is_some_and(|task| !task.confirm.is_empty()) {
            self.sound("ask");
        } else {
            self.act(Act::Idle, None);
        }
    }

    /// A text while she works turns down whatever she asks and goes to the brain with that no, or it waits for the end of
    /// the task.
    fn interject(&mut self, wish: Wish) {
        let task = self.tasks.now.as_mut().unwrap();
        let asked = mem::take(&mut task.confirm);
        // A no has room for nothing but words, and the demo cannot read.
        let bare = wish.about.is_none() && wish.pictures.is_empty() && wish.files.is_empty();
        let instead = (!asked.is_empty() && bare && !self.tasks.demo).then(|| wish.text.clone());
        for step in asked.iter().filter_map(|(_, step, _)| *step) {
            if let Entry::Step { status, .. } = &mut task.log[step] {
                *status = "skip";
            }
        }
        if let Some(text) = instead.clone() {
            task.log.push(Entry::Told { text });
        } else if let Some(next) = &mut task.next {
            let quote = wish.about.map(|about| format!("\n{}\n", cite(&about.text))).unwrap_or_default();
            next.text = format!("{}\n{quote}{}", next.text, wish.text).trim().into();
            next.pictures.extend(wish.pictures);
            next.files.extend(wish.files);
        } else {
            task.next = Some(wish);
        }
        if !asked.is_empty() {
            task.refused = instead.is_none();
            self.ask_on();
        }
        for (id, ..) in asked {
            self.reply(id, false, instead.clone());
        }
        self.show_panel();
    }

    /// News from whoever works on the task.
    pub(crate) fn news(&mut self, news: Brain) {
        if self.tasks.now.as_ref().is_none_or(|t| t.phase != Phase::Work) {
            return;
        }
        match news {
            Brain::Write(piece) => {
                self.tasks.now.as_mut().unwrap().draft += &piece;
                self.tasks.unseen = true;
                return;
            }
            Brain::Think(piece) => {
                self.tasks.now.as_mut().unwrap().thoughts += &piece;
                self.tasks.unseen = true;
                return;
            }
            Brain::Step(id, action) => {
                let label = self.describe(&action).label;
                let entry = Entry::Step { label, status: "run", unasked: false, id };
                let task = self.tasks.now.as_mut().unwrap();
                task.log.push(entry);
                task.thoughts.truncate(task.thoughts.trim_end().len());
                task.thoughts += "\n\n";
            }
            Brain::StepDone(id, end) => {
                if let Some(Entry::Step { status, unasked, .. }) = self.step(&id) {
                    *status = if end.failed { "skip" } else { "ok" };
                    *unasked = end.unasked;
                }
                let waiting = &mut self.tasks.now.as_mut().unwrap().confirm;
                let before = waiting.len();
                waiting.retain(|(known, ..)| *known != id);
                if waiting.len() < before {
                    self.ask_on();
                }
            }
            Brain::Say(text) => {
                let task = self.tasks.now.as_mut().unwrap();
                task.draft.clear();
                task.log.push(Entry::Say { text });
            }
            Brain::Picture(made) => self.tasks.now.as_mut().unwrap().log.push(Entry::Picture(made)),
            Brain::Confirm(id, action) => return self.confirm(id, &action),
            Brain::Done(end) => return self.done(&end),
            Brain::Locked => self.tasks.now.as_mut().unwrap().phase = Phase::Lock,
        }
        self.show_panel();
    }

    fn confirm(&mut self, id: String, action: &Value) {
        let question = self.describe(action);
        let task = self.tasks.now.as_mut().unwrap();
        if task.trusted {
            return self.reply(id, true, None);
        }
        let known = |e: &Entry| matches!(e, Entry::Step { id: known, .. } if *known == id);
        let running = |e: &Entry| matches!(e, Entry::Step { status: "run", .. });
        let step = task.log.iter().position(known).or_else(|| task.log.iter().rposition(running));
        if let Some(Entry::Step { status, .. }) = step.map(|i| &mut task.log[i]) {
            *status = "wait";
        }
        task.confirm.push_back((id, step, question));
        if task.confirm.len() == 1 {
            self.act(Act::Ask, None);
            self.sound("ask");
        }
        self.show_panel();
    }
}

impl Play {
    pub(crate) fn open_panel(&self) {
        self.drop_everything();
        self.with(|w| {
            w.open = true;
            w.bubble = None;
            w.tasks.writes = false;
            if w.tasks.now.as_ref().is_none_or(|t| t.phase == Phase::Done) {
                w.tasks.now = Some(Task::default());
            }
            w.g.target = None;
            w.g.at = kept(w.g.at, w.frame(), w.size);
            w.act(Act::Idle, None);
            w.show_panel();
        });
    }

    /// Asks for the password although nobody gave her a task.
    pub(crate) fn ask_password(&self) {
        if self.with(|w| w.tasks.begged || w.engaged(false)) {
            return;
        }
        self.open_panel();
        self.with(|w| {
            w.tasks.begged = true;
            w.tasks.now = Some(Task { phase: Phase::Lock, ..Task::default() });
            w.show_panel();
        });
    }

    pub(crate) fn open_letter(&self, item: Item) {
        self.with(|w| w.tasks.letter = Some((item, "open")));
        self.open_panel();
        self.with(|w| w.act(Act::Honk, Some(2600.)));
    }

    /// A letter that was dealt with elsewhere leaves its feed and need not lie open any longer.
    pub(crate) fn hear(&self, feeds: Vec<Feed>) {
        let settled = self.with(|w| {
            let idle = !w.tasks.writes;
            let gone = |item: &Item| feeds.iter().any(|feed| item.is_gone_from(feed));
            let letter = w.tasks.letter.take_if(|(item, state)| idle && *state == "open" && gone(item));
            w.hear(feeds);
            letter.map(|(item, _)| w.settle_news(item)).is_some()
        });
        if settled {
            self.close_panel();
        }
    }

    /// The word that goes with a letter arrived, or it did not. By then the letter may be closed.
    pub(crate) fn replied(&self, id: Id, arrived: bool) {
        let answered = self.with(|w| {
            let Some(at) = w.tasks.notes.iter().position(|note| note.id == id) else { return false };
            let Note { letter, text: note, .. } = w.tasks.notes.remove(at);
            let on_show = w.tasks.letter.take_if(|(shown, _)| *shown == letter).is_some();
            let now = w.moment.unix;
            if arrived {
                let LetterView { from, title, text, .. } = letter.view("sending");
                w.effects.push(Effect::Remember(Exchange {
                    at: now,
                    from: Some(from),
                    prompt: title,
                    answer: text,
                    note,
                    ..Exchange::default()
                }));
                w.settle_news(letter);
            } else if on_show {
                w.tasks.letter = Some((letter, "failed"));
                w.show_panel();
            } else {
                w.news.later(letter, now);
            }
            arrived && on_show
        });
        if answered {
            self.close_panel();
        }
    }

    pub(crate) fn close_panel(&self) {
        self.with(|w| {
            // One that was only put away comes back.
            if let Some((item, _)) = w.tasks.letter.take().filter(|(_, state)| *state != "sending") {
                w.news.later(item, w.moment.unix);
            }
            w.stop_task();
            w.tasks.now = None;
            w.open = false;
            w.g.pause = 600.;
            if w.quiet() {
                w.g.target = Some(w.home());
            }
            w.show_panel();
        });
    }

    fn send(&self, mut wish: Wish) {
        wish.text = wish.text.trim().into();
        if wish.is_empty() {
            return;
        }
        let words = wish.text.to_lowercase();
        let demo = self.with(|w| {
            if w.round().is_some() {
                w.interject(wish);
                return false;
            }
            let mut last = w.tasks.now.take().unwrap_or_default();
            if last.phase == Phase::Done {
                last.earlier.push(last.exchange(w.moment.unix));
            }
            let prompt = told(wish.about.as_ref(), &wish.text);
            let pictures = wish.pictures.iter().map(|picture| picture.url.clone()).collect();
            let files = wish.files.clone();
            let before = last.earlier.iter().map(round).collect();
            w.tasks.now = Some(Task {
                phase: Phase::Work,
                talk: last.talk.or(Some(w.moment.unix)),
                earlier: last.earlier,
                wish,
                next: last.next,
                ..Task::default()
            });
            w.tasks.round += 1;
            w.show_panel();
            if w.tasks.demo {
                return true;
            }
            if w.settings.brains.is_empty() {
                w.done(&serde_json::json!({ "problem": "noBrain" }));
            } else {
                w.effects.push(Effect::Task { id: w.tasks.round, prompt, pictures, before, files });
            }
            false
        });
        if demo {
            self.aside(crate::demo::play(self.clone(), words));
        }
    }

    /// Goes on with what was written while she was at work.
    pub(crate) fn carry_on(&self) {
        let next = self.with(|w| w.tasks.now.as_mut().filter(|t| t.phase == Phase::Done)?.next.take());
        if let Some(wish) = next {
            self.send(wish);
        }
    }

    pub(crate) fn panel(&self, act: PanelAct) {
        if !self.with(|w| w.open) {
            return;
        }
        match act {
            PanelAct::Send(wish) => self.send(wish),
            PanelAct::Password { text } => {
                let wish = self.with(|w| {
                    (w.tasks.tried, w.tasks.begged) = (true, false);
                    w.effects.push(Effect::Password(text));
                    w.tasks.now.as_ref().map(|task| task.wish.clone()).unwrap_or_default()
                });
                if wish.is_empty() {
                    return self.close_panel();
                }
                self.send(wish);
            }
            PanelAct::Allow => self.with(|w| w.answer(true)),
            PanelAct::Deny => self.with(|w| w.answer(false)),
            PanelAct::Trust => self.with(|w| {
                if let Some(task) = &mut w.tasks.now {
                    task.trusted = true;
                }
                w.answer(true);
            }),
            PanelAct::Stop => {
                self.with(|w| {
                    w.stop_task();
                    w.done(&serde_json::json!({ "problem": "ended" }));
                });
                self.carry_on();
            }
            PanelAct::New => self.with(|w| {
                w.tasks.now = Some(Task::default());
                w.tasks.writes = false;
                w.show_panel();
            }),
            PanelAct::Resume { talk, rounds } => self.with(|w| w.resume(talk, rounds)),
            PanelAct::Read { note } => self.with(|w| {
                if let Some((letter, _)) = w.tasks.letter.take_if(|(_, state)| *state != "sending") {
                    w.tasks.sent += 1;
                    let id = w.tasks.sent;
                    let sent = w.write_back(id, &letter, note.clone());
                    if sent {
                        w.tasks.notes.push(Note { id, letter: letter.clone(), text: note });
                    }
                    w.tasks.letter = Some((letter, if sent { "sending" } else { "failed" }));
                    w.show_panel();
                }
            }),
            PanelAct::Writes { on } => self.with(|w| w.tasks.writes = on),
            PanelAct::Link { url } => self.with(|w| w.effects.push(Effect::OpenLink(url))),
            PanelAct::Close => self.close_panel(),
        }
    }
}

impl World {
    /// The panel shows a letter or the end of a task, so it can make way.
    pub(crate) fn answered_all(&self) -> bool {
        self.reads() || (!self.tasks.writes && self.tasks.now.as_ref().is_some_and(|t| t.phase == Phase::Done))
    }

    /// Somebody gave her a task, and the panel still shows it.
    pub(crate) fn has_task(&self) -> bool {
        self.tasks.now.as_ref().is_some_and(|t| matches!(t.phase, Phase::Work | Phase::Done))
    }

    /// A letter lies open, and nobody is answering it.
    pub(crate) fn reads(&self) -> bool {
        !self.tasks.writes && self.tasks.letter.as_ref().is_some_and(|(_, state)| *state != "sending")
    }

    /// Shows a talk as it was after its last answer. A task at work and a letter come first.
    fn resume(&mut self, talk: f64, mut rounds: Vec<Exchange>) {
        let busy = self.works() || self.has_letter();
        let Some(last) = rounds.pop().filter(|_| !busy) else { return };
        self.tasks.now = Some(Task {
            phase: Phase::Done,
            talk: Some(talk),
            earlier: rounds,
            wish: Wish {
                text: last.prompt,
                about: last.about,
                pictures: last.pictures.into_iter().map(|small| Shot { small, ..Shot::default() }).collect(),
                files: last.files.into_iter().map(|name| Parcel { name, ..Parcel::default() }).collect(),
            },
            result: last.answer,
            log: last.made.into_iter().map(Entry::Picture).collect(),
            failed: last.failed,
            ..Task::default()
        });
        self.show_panel();
    }

    fn stop_task(&mut self) {
        if !self.tasks.demo && self.tasks.now.as_ref().is_some_and(|t| t.phase == Phase::Work) {
            self.effects.push(Effect::StopTask);
        }
    }

    /// The number of the task at work, or none once it was stopped or is done.
    pub(crate) fn round(&self) -> Option<Id> {
        self.tasks.now.as_ref().filter(|t| t.phase == Phase::Work).map(|_| self.tasks.round)
    }

    /// The answer to the last question, once.
    pub(crate) fn said(&mut self) -> Option<bool> {
        self.tasks.said.take()
    }
}
