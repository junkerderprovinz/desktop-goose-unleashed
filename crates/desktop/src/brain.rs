//! The brain that runs in this program.

use std::io::{self, ErrorKind};
use std::sync::Arc;
use std::time::Duration;

use goose_brain::{Event, Host, Job, KeyFile, Problem, Secrets, Verdict, grant, work};
use goose_core::{Brain as News, Helper, Ideas, Parcel, Round, Settings};
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::OnceCell;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::{AbortHandle, JoinHandle};

use crate::desk::{keys, sight};
use crate::store;

/// How long the end of the program waits for a key ring that is still asking the user for permission.
const FAREWELL: Duration = Duration::from_secs(2);

/// Hears the news of a running task, with the number of the task.
pub type Ear = Arc<dyn Fn(u32, News) + Send + Sync>;

/// None of its functions wait. The news of a task go to the [`Ear`].
pub struct Brain {
    /// There until the end.
    runtime: Option<Runtime>,
    host: Arc<OnceCell<Host>>,
    ear: Ear,
    task: Option<(AbortHandle, UnboundedSender<(String, Verdict)>)>,
}

impl Brain {
    pub fn new(ear: Ear) -> io::Result<Self> {
        Ok(Self { runtime: Some(Runtime::new()?), host: Arc::default(), ear, task: None })
    }

    /// Starts a task with everything the settings say about it, in place of the one before.
    pub fn work(&mut self, id: u32, task: Value) {
        self.stop();
        let (answers, given) = unbounded_channel();
        let (host, ear) = (self.host.clone(), self.ear.clone());
        let running = self.spawn(async move {
            let ear = |news| ear(id, news);
            match serde_json::from_value(task) {
                Ok(task) => follow(work(task, at_home(&host).await), given, &ear).await,
                Err(e) => ear(News::Done(json!(Problem::said(e)))),
            }
        });
        self.task = Some((running.abort_handle(), answers));
    }

    /// Answers the question with this id.
    pub fn answer(&self, id: String, verdict: Verdict) {
        if let Some((_, answers)) = &self.task {
            let _ = answers.send((id, verdict));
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
        self.spawn(async move { then(grant(wish, at_home(&host).await).await) });
    }

    fn spawn(&self, work: impl Future<Output = ()> + Send + 'static) -> JoinHandle<()> {
        self.runtime.as_ref().unwrap().spawn(work)
    }
}

impl Drop for Brain {
    fn drop(&mut self) {
        self.runtime.take().unwrap().shutdown_timeout(FAREWELL);
    }
}

struct KeyRing;

impl Secrets for KeyRing {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        keys::get(id)
    }

    fn keep(&self, id: &str, value: &str) -> io::Result<()> {
        keys::keep(id, value)
    }
}

/// Not every desktop on Linux has a key ring, and without one a file only this user can read takes its place.
struct Spare<R> {
    ring: R,
    file: KeyFile,
}

impl<R: Secrets> Secrets for Spare<R> {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        match self.ring.get(id) {
            Ok(None) => self.file.get(id),
            Err(e) if e.kind() != ErrorKind::PermissionDenied => self.file.get(id),
            other => other,
        }
    }

    fn keep(&self, id: &str, value: &str) -> io::Result<()> {
        match self.ring.keep(id, value) {
            // The file must not hold on to an old key.
            Ok(()) if self.file.get(id)?.is_some() => self.file.keep(id, ""),
            Err(e) if e.kind() != ErrorKind::PermissionDenied => self.file.keep(id, value),
            other => other,
        }
    }
}

fn desk() -> Host {
    match store::home() {
        Some(folder) if cfg!(target_os = "linux") => Host::desk(Spare { ring: KeyRing, file: KeyFile::new(folder) }),
        _ => Host::desk(KeyRing),
    }
}

// Finding out where the programs of the user are takes a moment, so nobody waits for it at the start.
async fn at_home(host: &OnceCell<Host>) -> &Host {
    host.get_or_init(async || tokio::task::spawn_blocking(|| sight::offer(desk())).await.expect("looking around never panics")).await
}

async fn follow(mut job: Job, mut answers: UnboundedReceiver<(String, Verdict)>, ear: &impl Fn(News)) {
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
            Some((id, verdict)) = answers.recv() => job.answer(&id, verdict),
        }
    }
}

/// A task as the brain reads it, put together from the settings.
pub fn task(prompt: &str, pictures: &[String], before: &[Round], files: &[Parcel], settings: &Settings) -> Value {
    let helper = settings.helper.unwrap_or(Helper::Goose);
    json!({
        "prompt": prompt,
        "pictures": pictures,
        "before": before,
        "files": files,
        "helper": helper,
        "name": settings.name(helper),
        "brain": thinker(settings),
        "painter": settings.painter,
        "ask": settings.ask,
        "folder": settings.folder,
        "tools": settings.tools,
        "sight": settings.sight,
    })
}

/// The wish for more notes and memes like these.
pub fn ideas(like: &Ideas, settings: &Settings) -> Value {
    json!({ "wish": "ideas", "brain": thinker(settings), "folder": settings.folder, "like": like })
}

fn thinker(settings: &Settings) -> Value {
    settings.brains.iter().find(|brain| brain["id"] == settings.brain).cloned().unwrap_or_else(|| json!({}))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::io::ErrorKind::{Other, PermissionDenied};
    use std::sync::{Mutex, MutexGuard};
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_task_takes_the_brain_that_was_picked() {
        let settings = json!({
            "helper": "booh",
            "names": { "goose": "Gerda", "booh": "" },
            "brains": [{ "id": 1, "client": "gemini" }, { "id": 2, "client": "codex" }],
            "brain": 2,
            "painter": { "id": 3, "client": "openai" },
        });
        let before = [Round { prompt: "Hello".into(), answer: "Honk".into(), ..Round::default() }];
        let file = Parcel { name: "a.txt".into(), kind: "text/plain".into(), data: "SG9uaw==".into() };
        let task = task("Tidy up", &[], &before, &[file], &serde_json::from_value(settings).unwrap());
        assert_eq!((&task["prompt"], &task["name"], &task["brain"]["client"]), (&json!("Tidy up"), &json!("Sir Booh"), &json!("codex")));
        assert_eq!(task["painter"]["client"], "openai");
        assert_eq!(task["before"], json!([{ "prompt": "Hello", "files": [], "answer": "Honk" }]));
        assert_eq!(task["files"], json!([{ "name": "a.txt", "kind": "text/plain", "data": "SG9uaw==" }]));
        assert_eq!((&task["ask"], &task["tools"], &task["sight"]), (&json!("always"), &json!([]), &json!(true)));
    }

    #[derive(Default)]
    struct Ring {
        keys: Mutex<HashMap<String, String>>,
        gone: Mutex<Option<io::ErrorKind>>,
    }

    impl Ring {
        fn open(&self) -> io::Result<MutexGuard<'_, HashMap<String, String>>> {
            match *self.gone.lock().unwrap() {
                Some(kind) => Err(kind.into()),
                None => Ok(self.keys.lock().unwrap()),
            }
        }
    }

    impl Secrets for Ring {
        fn get(&self, id: &str) -> io::Result<Option<String>> {
            Ok(self.open()?.get(id).cloned())
        }

        fn keep(&self, id: &str, value: &str) -> io::Result<()> {
            self.open()?.insert(id.into(), value.into());
            Ok(())
        }
    }

    fn without_ring(name: &str) -> Spare<Ring> {
        let folder = std::env::temp_dir().join(format!("goose-keys-{name}-{}", std::process::id()));
        Spare { ring: Ring { gone: Some(Other).into(), ..Ring::default() }, file: KeyFile::new(folder) }
    }

    #[test]
    fn without_a_key_ring_the_keys_lie_in_a_file() {
        let safe = without_ring("file");
        assert_eq!(safe.get("1").unwrap(), None);
        safe.keep("1", "secret").unwrap();
        assert_eq!(safe.get("1").unwrap().as_deref(), Some("secret"));
        safe.keep("1", "").unwrap();
        assert_eq!(safe.get("1").unwrap(), None);
    }

    #[test]
    fn a_key_from_the_file_moves_to_the_ring_with_the_next_change() {
        let safe = without_ring("ring");
        safe.keep("1", "old").unwrap();
        *safe.ring.gone.lock().unwrap() = None;
        assert_eq!(safe.get("1").unwrap().as_deref(), Some("old"));
        safe.keep("1", "new").unwrap();
        assert_eq!((safe.get("1").unwrap().as_deref(), safe.file.get("1").unwrap()), (Some("new"), None));
    }

    #[test]
    fn a_locked_key_ring_lets_nothing_into_the_file() {
        let safe = Spare { ring: Ring { gone: Some(PermissionDenied).into(), ..Ring::default() }, ..without_ring("locked") };
        assert!(safe.keep("1", "secret").is_err() && safe.get("1").is_err());
        assert_eq!(safe.file.get("1").unwrap(), None);
    }

    #[test]
    fn a_task_right_after_the_first_start_goes_to_claude_code() {
        let task = task("Tidy up", &[], &[], &[], &serde_json::from_value(json!({ "helper": "goose" })).unwrap());
        assert_eq!(task["brain"]["client"], "claude-code");
    }

    #[test]
    fn a_key_ring_that_still_asks_does_not_hold_up_the_end() {
        let brain = Brain::new(Arc::new(|_, _| {})).unwrap();
        let (begun, waits) = std::sync::mpsc::channel();
        brain.runtime.as_ref().unwrap().spawn_blocking(move || {
            begun.send(()).unwrap();
            std::thread::sleep(Duration::from_secs(20));
        });
        waits.recv().unwrap();
        let since = Instant::now();
        drop(brain);
        assert!(since.elapsed() < Duration::from_secs(3));
    }
}
