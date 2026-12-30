//! A message of a model, whole or as a stream of server-sent events.

use reqwest::Response;
use reqwest::header::CONTENT_TYPE;
use serde_json::{Map, Value};

use crate::chat::complaint;
use crate::job::Ui;
use crate::problem::Problem;

/// As the server sent it, because it wants the message back with everything it put in.
pub(crate) struct Message(pub Value);

impl From<Value> for Message {
    fn from(message: Value) -> Self {
        Message(message)
    }
}

impl Message {
    pub fn words(&self) -> String {
        words(&self.0)
    }

    pub fn thoughts(&self) -> String {
        thoughts(&self.0)
    }

    fn add(&mut self, delta: &Value) {
        let Value::Object(message) = &mut self.0 else { return };
        for (name, piece) in delta.as_object().into_iter().flatten() {
            if name == "tool_calls" {
                let calls = message.entry("tool_calls").or_insert_with(|| Value::Array(vec![]));
                piece.as_array().into_iter().flatten().for_each(|call| add_call(calls.as_array_mut().unwrap(), call));
            } else {
                add(message, name, piece);
            }
        }
    }
}

// Mistral puts words and thoughts into a list.
fn words(message: &Value) -> String {
    match &message["content"] {
        Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect(),
        content => content.as_str().unwrap_or_default().into(),
    }
}

// The API has no field for them, so every server took one of its own.
fn thoughts(message: &Value) -> String {
    let own = ["reasoning_content", "reasoning"].into_iter().find_map(|name| message[name].as_str().filter(|text| !text.is_empty()));
    let listed = message["content"].as_array().into_iter().flatten().flat_map(|part| part["thinking"].as_array().into_iter().flatten());
    own.map_or_else(|| listed.filter_map(|part| part["text"].as_str()).collect(), Into::into)
}

fn add(to: &mut Map<String, Value>, name: &str, piece: &Value) {
    let named = matches!(name, "role" | "type" | "id" | "name" | "index");
    match (to.get_mut(name), piece) {
        (_, Value::Null) => {}
        (Some(Value::String(old)), Value::String(new)) if named => {
            if !new.is_empty() {
                old.clone_from(new);
            }
        }
        (Some(Value::String(old)), Value::String(new)) => *old += new,
        (Some(Value::Array(old)), Value::Array(new)) => old.extend(new.iter().cloned()),
        (Some(Value::Object(old)), Value::Object(new)) => new.iter().for_each(|(name, piece)| add(old, name, piece)),
        _ => {
            to.insert(name.into(), piece.clone());
        }
    }
}

// Some servers leave the number out and some give every call the same one, but then each comes with an id.
fn add_call(calls: &mut Vec<Value>, piece: &Value) {
    let id = piece["id"].as_str().filter(|id| !id.is_empty());
    let goes_on = |call: &Value| id.is_none_or(|id| call["id"] == id) && (piece["index"].is_null() || call["index"] == piece["index"]);
    match (calls.iter_mut().rev().find(|call| goes_on(call)), piece) {
        (Some(Value::Object(call)), Value::Object(piece)) => piece.iter().for_each(|(name, piece)| add(call, name, piece)),
        _ => calls.push(piece.clone()),
    }
}

pub(crate) fn is_one(response: &Response) -> bool {
    let kind = response.headers().get(CONTENT_TYPE).and_then(|kind| kind.to_str().ok());
    response.status().is_success() && kind.is_some_and(|kind| kind.contains("text/event-stream"))
}

/// The lines of an answer while it comes in.
pub(crate) struct Lines {
    response: Response,
    rest: Vec<u8>,
    open: bool,
}

impl Lines {
    pub fn of(response: Response) -> Self {
        Lines { response, rest: Vec::new(), open: true }
    }

    pub async fn next(&mut self) -> reqwest::Result<Option<String>> {
        loop {
            // A character may be cut in two between chunks, but never within a line.
            if let Some(end) = self.rest.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.rest.drain(..=end).collect();
                return Ok(Some(String::from_utf8_lossy(&line).trim_end().into()));
            }
            if !self.open {
                return Ok(None);
            }
            match self.response.chunk().await? {
                Some(bytes) => self.rest.extend_from_slice(&bytes),
                None => {
                    self.open = false;
                    self.rest.push(b'\n');
                }
            }
        }
    }
}

/// Puts the message together and tells its pieces on the way. A server that fails in the middle says so there.
pub(crate) async fn listen(response: Response, ui: &Ui) -> Result<Message, Problem> {
    let mut message = Message(Value::Object(Map::new()));
    let mut lines = Lines::of(response);
    while let Some(line) = lines.next().await.map_err(Problem::said)? {
        let Some(data) = line.strip_prefix("data:").map(str::trim).filter(|data| !data.is_empty()) else { continue };
        if data == "[DONE]" {
            break;
        }
        let event: Value = serde_json::from_str(data)?;
        if !event["error"].is_null() {
            return Err(Problem::said(complaint(data)));
        }
        let delta = &event["choices"][0]["delta"];
        message.add(delta);
        ui.think(&thoughts(delta));
        ui.write(&words(delta));
    }
    if message.0.as_object().is_some_and(Map::is_empty) {
        return Err(Problem::said("The model gave no answer."));
    }
    for call in message.0["tool_calls"].as_array_mut().into_iter().flatten() {
        call.as_object_mut().into_iter().for_each(|call| drop(call.remove("index")));
    }
    Ok(message)
}
