use std::fmt;

use serde::Serialize;
use serde_json::{Map, Value, json};

/// A failure the page can put into words: `id` names the sentence, `params` fill it in.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    #[serde(rename = "problem")]
    pub id: &'static str,
    pub params: Map<String, Value>,
}

impl Problem {
    pub(crate) fn new(id: &'static str) -> Self {
        Problem { id, params: Map::new() }
    }

    pub(crate) fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.params.insert(name.into(), value.into());
        self
    }

    /// A failure that comes with its own words.
    pub fn said(text: impl fmt::Display) -> Self {
        Problem::new("said").with("text", text.to_string())
    }

    pub(crate) fn no_answer(address: &str) -> Self {
        Problem::new("noAnswer").with("address", address)
    }

    /// The same as text, for a model that has to make sense of it.
    pub(crate) fn text(&self) -> &str {
        self.params.get("text").and_then(Value::as_str).unwrap_or(self.id)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} {}", self.id, json!(self.params))
    }
}

impl std::error::Error for Problem {}

impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        Problem::said(e)
    }
}

impl From<serde_json::Error> for Problem {
    fn from(e: serde_json::Error) -> Self {
        Problem::said(e)
    }
}

impl From<url::ParseError> for Problem {
    fn from(e: url::ParseError) -> Self {
        Problem::said(e)
    }
}
