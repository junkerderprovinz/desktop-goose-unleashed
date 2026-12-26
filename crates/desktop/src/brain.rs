//! The brain that runs in this program.

use std::io;
use std::sync::Arc;

use goose_brain::{Event, Host, Job, Problem, Secrets, grant, work};
use goose_core::{Brain as News, Helper, Settings};
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::OnceCell;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;

use crate::desk::{keys, sight};

/// Hears the news of a running task.
pub type Ear = Arc<dyn Fn(News) + Send + Sync>;

/// None of its functions wait. The news of a task go to the [`Ear`].
pub struct Brain {
    runtime: Runtime,
    host: Arc<OnceCell<Host>>,
    ear: Ear,
    task: Option<(AbortHandle, UnboundedSender<(String, bool)>)>,
}

impl Brain {
    pub fn new(ear: Ear) -> io::Result<Self> {
        Ok(Self { runtime: Runtime::new()?, host: Arc::default(), ear, task: None })
    }

    /// Starts a task with everything the settings say about it, in place of the one before.
    pub fn work(&mut self, task: Value) {
        self.stop();
        let (answers, given) = unbounded_channel();
        let (host, ear) = (self.host.clone(), self.ear.clone());
        let running = self.runtime.spawn(async move {
            match serde_json::from_value(task) {
                Ok(task) => follow(work(task, at_home(&host).await), given, &ear).await,
                Err(e) => ear(News::Done(json!(Problem::said(e)))),
            }
        });
        self.task = Some((running.abort_handle(), answers));
    }

    /// Answers the question with this id.
    pub fn answer(&self, id: &str, ok: bool) {
        if let Some((_, answers)) = &self.task {
            let _ = answers.send((id.into(), ok));
        }
    }

    pub fn stop(&mut self) {
        if let Some((running, _)) = self.task.take() {
            running.abort();
        }
    }

    /// Asks for something other than a task, see [`grant`].
    pub fn wish(&self, wish: Value, then: impl FnOnce(Value) + Send + 'static) {
        let host = self.host.clone();
        self.runtime.spawn(async move { then(grant(wish, at_home(&host).await).await) });
    }
}

struct KeyRing;

impl Secrets for KeyRing {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        keys::get(id).map_err(io::Error::other)
    }

    fn keep(&self, id: &str, value: &str) -> io::Result<()> {
        keys::keep(id, value).map_err(io::Error::other)
    }
}

// Finding out where the programs of the user are takes a moment, so nobody waits for it at the start.
async fn at_home(host: &OnceCell<Host>) -> &Host {
    host.get_or_init(async || tokio::task::spawn_blocking(|| sight::offer(Host::desk(KeyRing))).await.expect("looking around never panics"))
        .await
}

async fn follow(mut job: Job, mut answers: UnboundedReceiver<(String, bool)>, ear: &Ear) {
    loop {
        tokio::select! {
            event = job.next() => {
                let Some(event) = event else { return };
                let over = matches!(event, Event::Done(_));
                ear(serde_json::from_value(json!(event)).expect("both speak the words of the socket"));
                if over {
                    return;
                }
            }
            Some((id, ok)) = answers.recv() => job.answer(&id, ok),
        }
    }
}

/// A task as the brain reads it, put together from the settings.
pub fn task(prompt: &str, settings: &Settings) -> Value {
    let helper = settings.helper.unwrap_or(Helper::Goose);
    json!({
        "prompt": prompt,
        "helper": helper,
        "name": settings.name(helper),
        "brain": settings.brains.iter().find(|brain| brain["id"] == settings.brain).unwrap_or(&json!({})),
        "ask": settings.ask,
        "folder": settings.folder,
        "tools": settings.tools,
        "sight": settings.sight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_takes_the_brain_that_was_picked() {
        let settings = json!({
            "helper": "booh",
            "names": { "goose": "Gerda", "booh": "" },
            "brains": [{ "id": 1, "client": "gemini" }, { "id": 2, "client": "codex" }],
            "brain": 2,
        });
        let task = task("Tidy up", &serde_json::from_value(settings).unwrap());
        assert_eq!((&task["prompt"], &task["name"], &task["brain"]["client"]), (&json!("Tidy up"), &json!("Sir Booh"), &json!("codex")));
        assert_eq!((&task["ask"], &task["tools"], &task["sight"]), (&json!("always"), &json!([]), &json!(true)));
    }

    #[test]
    fn a_task_right_after_the_first_start_goes_to_claude_code() {
        let task = task("Tidy up", &serde_json::from_value(json!({ "helper": "goose" })).unwrap());
        assert_eq!(task["brain"]["client"], "claude-code");
    }
}
