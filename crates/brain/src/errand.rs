use std::time::Duration;

use tokio::time::timeout;

use crate::attachments::{self, Attachment};
use crate::catalog::{self, Agent, Protocol};
use crate::easel::Easel;
use crate::host::{Host, Place, blocking};
use crate::job::{Event, Job, Ui, Verdict};
use crate::mcp::{self, Server};
use crate::problem::Problem;
use crate::settings::{Brain, Leash, Picture, Round, Task, Tool};
use crate::toolbox::unfold;
use crate::{acp, chat, claude};

/// How long an agent or a tool may take to say hello.
pub const PATIENCE: Duration = Duration::from_secs(60);

const APPROVED: &str = "The user approves every action, so you may work anywhere you can reach, \
    not only in the work folder.";
const FREE: &str = "Nobody checks your actions before they happen. You may work anywhere you can \
    reach, but do only what the task calls for, and nothing that cannot be undone unless the task \
    asks for exactly that.";
const BUBBLE: &str = "Your words appear in a small speech bubble. It shows Markdown with headings, lists, \
    links, code and small tables, but no HTML and no pictures. Format only what gets easier to read by it, and \
    keep an answer to a few sentences unless the user asks for more.";
/// A task can take minutes, and the user should see at once that it was understood.
const FIRST: &str = "Before you use the first tool, say in one short sentence of your own what you \
    are about to look at or do for this request, and then get on with it. What you can answer right \
    away needs no such sentence.";

const SIGHT: &str = "With the knightsight tools you can see and use the windows on the user's computer.";

const PAINTER: &str = "When the user wants a picture, make it with the tool make_picture. It appears in the bubble by itself.";

const GOOSE: &str = "You are a cheeky goose. Do every task well and completely, but grumble about \
    it: one short, dry remark before you start and one when you are done. Tease the user, never \
    insult them. Facts, warnings and what a command will change stay plain and exact, and whatever \
    you write for others to read, such as files, mails and code, carries none of this.";
const BOOH: &str = "You are a small, polite ghost. Be kind and keep it short.";
const RACCOON: &str = "You are a crafty raccoon who never got caught. Do every task well and completely, and talk \
    about it like a gentleman thief about a job: one short, dry remark before you start and one when you are done. \
    Never take or move anything the user did not ask for. Facts, warnings and what a command will change stay plain \
    and exact, and whatever you write for others to read, such as files, mails and code, carries none of this.";

/// How much of the talk a brain is told, and how much of one thing that was said.
const TALK: usize = 24_000;
const WORDS: usize = 4_000;

/// Every task starts with a brain that remembers nothing, so an answer to it brings the end of the talk along.
fn latest(before: &[Round], dir: Option<&str>) -> Vec<Round> {
    let cut = |text: &str| text.chars().take(WORDS).collect::<String>();
    let mut room = TALK;
    let mut rounds = Vec::new();
    for Round { prompt, files, answer } in before.iter().rev() {
        let prompt = if prompt.is_empty() && files.is_empty() { "(a picture)" } else { prompt };
        let mut round = Round { prompt: cut(prompt), answer: cut(answer), ..Round::default() };
        if !files.is_empty() {
            round.prompt = format!("{}\n{}", round.prompt, attachments::recalled(files, dir)).trim_start().into();
        }
        let Some(left) = room.checked_sub(round.prompt.chars().count() + round.answer.chars().count()) else { break };
        room = left;
        rounds.push(round);
    }
    rounds.reverse();
    rounds
}

fn talk(rounds: &[Round]) -> String {
    let rounds: String = rounds.iter().map(|Round { prompt, answer, .. }| format!("\nUser: {prompt}\nYou: {answer}\n")).collect();
    format!("\nThe user goes on with a talk you two are having. It went like this so far:\n{rounds}")
}

/// Everything a brain needs for a task.
pub struct Errand {
    /// With its key, if it is a model.
    pub brain: Brain,
    /// Only where the brain can reach it.
    pub painter: Option<Brain>,
    /// Where an agent finds the brush. A model has it among its other tools.
    pub easel: Option<Easel>,
    pub agent: Agent,
    pub ask: Leash,
    pub tools: Vec<Server>,
    /// Whether it is told about the computer and may use it.
    pub hands: bool,
    /// What was said before. An agent finds it in the words about the place instead.
    pub before: Vec<Round>,
    pub prompt: String,
    pub pictures: Vec<Picture>,
    pub files: Vec<Attachment>,
    pub place: Place,
    pub host: Host,
}

impl Errand {
    async fn prepare(task: Task, agent: Agent, host: Host) -> Result<Self, Problem> {
        let chat = matches!(agent.protocol, Protocol::Chat);
        let mut place = host.prepare(&task.folder, chat).await?;
        let leash = if task.ask == Leash::Never { FREE } else { APPROVED };
        place.about += &format!("\n{leash}\n\n{BUBBLE} {FIRST}\n");
        // Miniassistant has a character and a name of its own.
        if task.brain.client != "miniassistant" {
            match task.helper.as_deref() {
                Some("goose") => place.about += &format!("\n{GOOSE}\n"),
                Some("booh") => place.about += &format!("\n{BOOH}\n"),
                Some("raccoon") => place.about += &format!("\n{RACCOON}\n"),
                _ => {}
            }
            if !task.name.is_empty() {
                place.about += &format!("\nThe user calls you {}.\n", task.name);
            }
        }
        // Miniassistant works with tools of its own on its own machine, where a path of this one leads nowhere.
        let dir = (task.brain.client != "miniassistant").then(|| place.dir.clone());
        let mut before = latest(&task.before, dir.as_deref());
        if !before.is_empty() && !chat {
            place.about += &talk(&std::mem::take(&mut before));
        }
        let sight = host.sight.clone().filter(|_| task.sight && agent.tools);
        if sight.is_some() {
            place.about += &format!("\n{SIGHT}\n");
        }
        let mut tools: Vec<Server> = sight.into_iter().collect();
        let relay = host.relay.as_ref().filter(|_| agent.tools && !chat);
        let painter = task.painter.filter(|_| chat || relay.is_some());
        let mut easel = None;
        if painter.is_some() {
            place.about += &format!("\n{PAINTER}\n");
            if let Some(relay) = relay {
                let set_up = Easel::set_up().await?;
                tools.push(set_up.server(relay)?);
                easel = Some(set_up);
            }
        }
        for tool in &task.tools {
            let mut server = unfold(tool, &host).await?;
            while tools.iter().any(|t| t.name == server.name) {
                server.name += "-2";
            }
            tools.push(server);
        }
        let mut brain = task.brain;
        if chat {
            brain.key = host.key(&brain.id, &brain.key).await?;
        }
        let files = blocking(move || attachments::unpack(task.files, dir.as_deref())).await?;
        let mut prompt = task.prompt;
        if !files.is_empty() {
            prompt = format!("{prompt}\n\n{}", attachments::listed(&files)).trim_start().into();
        }
        Ok(Errand {
            brain,
            painter,
            easel,
            agent,
            ask: task.ask,
            tools,
            hands: true,
            before,
            prompt,
            pictures: task.pictures,
            files,
            place,
            host,
        })
    }

    async fn run(&self, ui: &Ui) -> Result<String, Problem> {
        let work = async {
            match self.agent.protocol {
                Protocol::Claude => claude::work(self, ui).await,
                Protocol::Acp => acp::work(self, ui).await,
                Protocol::Chat => chat::work(self, ui).await,
            }
        };
        let (Some(easel), Some(painter)) = (&self.easel, &self.painter) else { return work.await };
        tokio::select! {
            how = work => how,
            never = easel.serve(painter, self, ui) => match never {},
        }
    }

    async fn greet(&self) -> Result<String, Problem> {
        match self.agent.protocol {
            Protocol::Claude => claude::greet(self).await,
            Protocol::Acp => acp::greet(self).await,
            Protocol::Chat => chat::greet(self).await,
        }
    }
}

/// Hands a task to its brain.
pub fn work(task: Task, host: &Host) -> Job {
    let agent = catalog::agent(&task.brain.client);
    work_with(agent, task, host)
}

pub(crate) fn work_with(agent: Agent, task: Task, host: &Host) -> Job {
    let host = host.clone();
    Job::start(task.ask == Leash::Never, |ui| async move { Errand::prepare(task, agent, host).await?.run(&ui).await })
}

/// Has a brain answer out of its head. It hears nothing about the computer, and whatever it wants to do is refused.
pub(crate) async fn ponder(brain: Brain, folder: &str, prompt: String, host: &Host) -> Result<String, Problem> {
    let agent = catalog::agent(&brain.client);
    let task = Task { brain, folder: folder.into(), prompt, ..Task::default() };
    let errand = Errand { hands: false, ..Errand::prepare(task, agent, host.clone()).await? };
    let mut job = Job::start(false, |ui| async move { errand.run(&ui).await });
    loop {
        match job.next().await {
            Some(Event::Confirm(id, _)) => job.answer(&id, Verdict::No),
            Some(Event::Done(how)) => return how,
            Some(_) => {}
            None => return Err(Problem::new("ended")),
        }
    }
}

/// Finds out whether a brain is there, without giving it anything to do, and returns its name.
pub async fn greet(brain: Brain, folder: &str, host: &Host) -> Result<String, Problem> {
    let agent = catalog::agent(&brain.client);
    greet_with(agent, brain, folder, host).await
}

pub(crate) async fn greet_with(agent: Agent, brain: Brain, folder: &str, host: &Host) -> Result<String, Problem> {
    let address = if brain.command.is_empty() { &brain.address } else { &brain.command };
    let late = Problem::no_answer(address);
    let task = Task { brain, folder: folder.into(), ..Task::default() };
    let hello = async { Errand::prepare(task, agent, host.clone()).await?.greet().await };
    timeout(PATIENCE, hello).await.unwrap_or(Err(late))
}

/// Opens a tool server and returns the names of what it offers.
pub async fn knock(tool: &Tool, folder: &str, host: &Host) -> Result<Vec<String>, Problem> {
    let names = [&tool.name, &tool.command, &tool.address];
    let name = names.into_iter().find(|n| !n.is_empty());
    let gone = Problem::new("toolGone");
    let gone = if let Some(name) = name { gone.with("name", name.as_str()) } else { gone };
    let place = host.prepare(folder, false).await?;
    let server = unfold(tool, host).await?;
    match timeout(PATIENCE, mcp::connect(&server, host, &place.dir)).await {
        Ok(Ok(open)) => Ok(open.tools.into_iter().map(|t| t.name).collect()),
        Ok(Err(problem)) if problem.id == "badKey" => Err(problem),
        _ => Err(gone),
    }
}
