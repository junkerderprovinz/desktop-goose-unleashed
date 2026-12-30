use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    Brain, Calendar, Feed, Host, Id, Ideas, Problem, Tool, agenda, greet, ideas, keep, knock, models, news, painters, reply, search,
};

#[derive(Deserialize)]
#[serde(tag = "wish", rename_all = "lowercase")]
enum Wish {
    Greet {
        brain: Brain,
        #[serde(default)]
        folder: String,
    },
    Knock {
        tool: Box<Tool>,
        #[serde(default)]
        folder: String,
    },
    Models {
        brain: Brain,
    },
    Painters {
        painter: Brain,
    },
    Agenda {
        calendars: Vec<Calendar>,
        from: i64,
        to: i64,
        #[serde(default)]
        zone: String,
    },
    News {
        feeds: Vec<Feed>,
    },
    Reply {
        feed: Feed,
        to: String,
        #[serde(default)]
        note: String,
    },
    Ideas {
        brain: Brain,
        #[serde(default)]
        folder: String,
        like: Ideas,
    },
    Search {
        query: String,
    },
    Keep {
        id: Id,
        #[serde(default)]
        value: Option<String>,
    },
}

/// Grants what the settings ask for, in the words of the page. The answer is a `result`, or a
/// `problem` with its `params`.
pub async fn grant(wish: Value, host: &Host) -> Value {
    match answer(wish, host).await {
        Ok(result) => json!({ "result": result }),
        Err(problem) => json!(problem),
    }
}

async fn answer(wish: Value, host: &Host) -> Result<Value, Problem> {
    Ok(match serde_json::from_value(wish)? {
        Wish::Greet { brain, folder } => json!(greet(brain, &folder, host).await?),
        Wish::Knock { tool, folder } => json!(knock(&tool, &folder, host).await?),
        Wish::Models { brain } => json!(models(&brain, host).await?),
        Wish::Painters { painter } => json!(painters(&painter, host).await?),
        Wish::Agenda { calendars, from, to, zone } => json!(agenda(&calendars, from, to, &zone, host).await),
        Wish::News { feeds } => json!(news(&feeds, host).await),
        Wish::Reply { feed, to, note } => json!(reply(&feed, &to, &note, host).await?),
        Wish::Ideas { brain, folder, like } => json!(ideas(brain, &folder, &like, host).await?),
        Wish::Search { query } => json!(search(&query, host).await?),
        Wish::Keep { id, value } => json!(keep(&id, &value.unwrap_or_default(), host).await?),
    })
}
