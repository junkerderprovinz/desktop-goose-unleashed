use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use serde::{Serialize, Serializer};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;
use tokio::task::AbortHandle;

use crate::problem::Problem;

/// What the page hears about a task. As JSON it is `{"event": name, "args": [..]}`.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The brain is about to do something.
    Step(String, Action),
    /// The step with this id is over.
    StepDone(String, Outcome),
    Say(String),
    /// The next piece of what is being written. [`Event::Say`] or [`Event::Done`] brings the whole text.
    Write(String),
    /// The next piece of the thoughts behind it.
    Think(String),
    /// The step with this id waits for [`Job::answer`].
    Confirm(String, Action),
    /// A picture that was made: its file in the work folder, and a small one that holds itself in its address.
    Picture(String, String),
    /// The last event, with the closing words or what went wrong.
    Done(Result<String, Problem>),
}

impl Serialize for Event {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (event, args) = match self {
            Event::Step(id, action) => ("step", json!([id, action])),
            Event::StepDone(id, outcome) => ("stepDone", json!([id, outcome])),
            Event::Say(text) => ("say", json!([text])),
            Event::Write(piece) => ("write", json!([piece])),
            Event::Think(piece) => ("think", json!([piece])),
            Event::Confirm(id, action) => ("confirm", json!([id, action])),
            Event::Picture(file, url) => ("picture", json!([{ "file": file, "url": url }])),
            Event::Done(Ok(text)) => ("done", json!([{ "text": text }])),
            Event::Done(Err(problem)) => {
                let mut how = problem.params.clone();
                how.insert("problem".into(), problem.id.into());
                ("done", json!([how]))
            }
        };
        json!({ "event": event, "args": args }).serialize(serializer)
    }
}

/// What a brain does in one step. The page has words for the known tools, the others bring a title.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Action {
    Tool {
        tool: String,
        input: Value,
    },
    Other {
        title: String,
        /// What an agent says it does, such as `read` or `execute`.
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<String>,
        detail: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Outcome {
    pub failed: bool,
    /// Whether it changed something without a question it should have asked.
    pub unasked: bool,
}

/// What the user says to a question.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Yes,
    No,
    /// Not this, but what the words say.
    Instead(String),
}

impl Verdict {
    pub fn of(ok: bool, instead: Option<String>) -> Self {
        if ok { Verdict::Yes } else { instead.map_or(Verdict::No, Verdict::Instead) }
    }

    /// What a brain is told in place of a result, unless it was a yes.
    pub(crate) fn refusal(&self) -> Option<String> {
        match self {
            Verdict::Yes => None,
            Verdict::No => Some("The user declined this action. Do not try it another way.".into()),
            Verdict::Instead(text) => {
                Some(format!("The user declined this action and said what to do instead. Go on with the task that way:\n{text}"))
            }
        }
    }
}

/// A running task. Dropping it ends the task and every program it started.
pub struct Job {
    events: UnboundedReceiver<Event>,
    answers: Answers,
    task: AbortHandle,
}

/// Who waits for an answer about which step. An agent can ask about the same one again before it has the first.
type Answers = Arc<Mutex<HashMap<String, VecDeque<oneshot::Sender<Verdict>>>>>;

impl Job {
    pub(crate) fn start<F>(free: bool, work: impl FnOnce(Ui) -> F) -> Self
    where
        F: Future<Output = Result<String, Problem>> + Send + 'static,
    {
        let (events, heard) = unbounded_channel();
        let answers = Answers::default();
        let running = work(Ui { events: events.clone(), answers: answers.clone(), free });
        let task = tokio::spawn(async move {
            let how = running.await;
            let _ = events.send(Event::Done(how));
        });
        Job { events: heard, answers, task: task.abort_handle() }
    }

    /// The next event, or nothing after [`Event::Done`] and once the task was stopped.
    pub async fn next(&mut self) -> Option<Event> {
        self.events.recv().await
    }

    /// Answers the oldest question about a step.
    pub fn answer(&self, id: &str, verdict: Verdict) {
        if let Some(waiting) = self.answers.lock().unwrap().get_mut(id).and_then(VecDeque::pop_front) {
            let _ = waiting.send(verdict);
        }
    }

    pub fn stop(&self) {
        self.task.abort();
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The way from a brain to whoever watches the task.
#[derive(Clone)]
pub(crate) struct Ui {
    events: UnboundedSender<Event>,
    answers: Answers,
    /// Off the leash every question is answered with a yes.
    free: bool,
}

impl Ui {
    pub fn nobody() -> Self {
        Ui { events: unbounded_channel().0, answers: Answers::default(), free: false }
    }

    fn tell(&self, event: Event) {
        let _ = self.events.send(event);
    }

    pub fn step(&self, id: &str, action: Action) {
        self.tell(Event::Step(id.into(), action));
    }

    pub fn step_done(&self, id: &str, outcome: Outcome) {
        self.tell(Event::StepDone(id.into(), outcome));
    }

    pub fn say(&self, text: &str) {
        self.tell(Event::Say(text.into()));
    }

    pub fn write(&self, piece: &str) {
        if !piece.is_empty() {
            self.tell(Event::Write(piece.into()));
        }
    }

    pub fn think(&self, piece: &str) {
        if !piece.is_empty() {
            self.tell(Event::Think(piece.into()));
        }
    }

    pub fn picture(&self, file: &str, url: String) {
        self.tell(Event::Picture(file.into(), url));
    }

    pub async fn confirm(&self, id: String, action: Action) -> Verdict {
        if self.free {
            return Verdict::Yes;
        }
        let (answer, waiting) = oneshot::channel();
        {
            let mut answers = self.answers.lock().unwrap();
            let queue = answers.entry(id.clone()).or_default();
            // A brain can take a question back, and the next answer is not for that one.
            queue.retain(|asked| !asked.is_closed());
            queue.push_back(answer);
        }
        self.tell(Event::Confirm(id, action));
        waiting.await.unwrap_or(Verdict::No)
    }
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt;

    use super::*;

    #[tokio::test]
    async fn questions_about_the_same_step_are_answered_in_their_order() {
        let mut job = Job::start(false, |ui| async move {
            let ask = || ui.confirm("a".into(), Action::Tool { tool: "Bash".into(), input: Value::Null });
            let (first, second) = tokio::join!(ask(), ask());
            Ok(format!("{first:?} {second:?}"))
        });
        job.next().await;
        job.next().await;
        job.answer("a", Verdict::Yes);
        job.answer("a", Verdict::No);
        assert_eq!(job.next().await, Some(Event::Done(Ok("Yes No".into()))));
    }

    #[tokio::test]
    async fn an_answer_skips_a_question_that_was_taken_back() {
        let mut job = Job::start(false, |ui| async move {
            let ask = || ui.confirm("a".into(), Action::Tool { tool: "Bash".into(), input: Value::Null });
            assert!(ask().now_or_never().is_none());
            Ok(format!("{:?}", ask().await))
        });
        job.next().await;
        job.next().await;
        job.answer("a", Verdict::Yes);
        assert_eq!(job.next().await, Some(Event::Done(Ok("Yes".into()))));
    }
}
