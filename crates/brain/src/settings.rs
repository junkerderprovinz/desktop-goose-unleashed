//! The connections as the settings store them.

use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Number;

/// The page counts its connections with numbers, the keys go by text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Id {
    Number(Number),
    Text(String),
}

impl Default for Id {
    fn default() -> Self {
        Id::Text(String::new())
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Id::Number(n) => n.fmt(f),
            Id::Text(t) => t.fmt(f),
        }
    }
}

/// An agent or a model. A `key` typed in wins over the one kept for `id`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Brain {
    pub id: Id,
    pub client: String,
    pub command: String,
    pub address: String,
    pub model: String,
    pub key: String,
}

/// A tool server, or one of the ready tools that unfold into one.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tool {
    pub id: Id,
    pub client: String,
    pub name: String,
    pub command: String,
    pub address: String,
    pub key: String,
    pub asks: Vec<Ask>,
    pub env: HashMap<String, String>,
    pub email: String,
    pub imap: String,
    pub smtp: String,
    pub write_to: String,
}

/// A variable a tool wants to be started with. A secret one lies with the keys.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    pub name: String,
    pub secret: bool,
}

/// A CalDAV account, or without a user a link that is a secret itself.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Calendar {
    pub id: Id,
    pub client: String,
    pub address: String,
    pub user: String,
}

/// A feed to follow. Its address can carry a token, so it lies with the keys.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Feed {
    pub id: Id,
    pub name: String,
}

/// When the user is asked before an action.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Leash {
    #[default]
    Always,
    /// Looking around in the work folder passes without a question.
    Changes,
    Never,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Task {
    pub brain: Brain,
    pub helper: Option<String>,
    /// What the user calls the helper.
    pub name: String,
    pub ask: Leash,
    pub folder: String,
    pub tools: Vec<Tool>,
    /// Whether the brain may see and use the windows of the computer.
    pub sight: bool,
    pub prompt: String,
}
