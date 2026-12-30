use std::process::{ExitStatus, Stdio};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::time::{sleep, timeout};

use crate::host::Host;
use crate::problem::Problem;
use crate::system::{self, Group};

pub type Env = Vec<(String, String)>;

/// How long a program that was asked to stop may tidy up.
const GRACE: Duration = Duration::from_secs(2);
/// How many minutes a command of a model may take.
const MINUTES: u64 = 30;
/// How many bytes of what it prints are kept.
const KEPT: usize = 400_000;
/// How long its last lines may take to arrive once it is over.
const LAST: Duration = Duration::from_millis(500);

/// A program that talks in lines. Dropping it ends it and everything it started.
pub struct Program {
    tree: Option<Tree>,
    input: UnboundedSender<String>,
    lines: UnboundedReceiver<String>,
    /// What asks it to stop, because only it can end what it started in a group of its own.
    goodbye: Option<String>,
}

impl Program {
    /// Starts an agent or a tool server. What it writes to stderr goes to the log.
    pub fn start(host: &Host, command: Command, dir: &str, env: &Env) -> Result<Self, Problem> {
        let mut tree = Tree::start(host, command, dir, env)?;
        let (lines, heard) = unbounded_channel();
        forward(tree.child.stdout.take(), move |line| {
            let _ = lines.send(line);
        });
        forward(tree.child.stderr.take(), |line| eprintln!("{line}"));
        let input = writer(tree.child.stdin.take());
        Ok(Program { tree: Some(tree), input, lines: heard, goodbye: None })
    }

    pub fn send(&self, line: String) {
        // A program that quit early has closed the pipe, and its end already tells.
        let _ = self.input.send(line);
    }

    /// The next line it prints, or nothing once it is over.
    pub async fn next(&mut self) -> Option<String> {
        self.lines.recv().await
    }

    /// Has it hear this line when it is dropped before it is [`done`](Self::done).
    pub fn on_stop(&mut self, line: String) {
        self.goodbye = Some(line);
    }

    /// It did its work, and what it opened for the user may stay.
    pub fn done(&mut self) {
        self.goodbye = None;
        self.tree.iter_mut().for_each(|tree| tree.group.release());
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        if let (Some(goodbye), Some(tree)) = (self.goodbye.take(), self.tree.take()) {
            self.send(goodbye);
            tokio::spawn(async move {
                sleep(GRACE).await;
                drop(tree);
            });
        }
    }
}

/// Runs a command of a model and returns what it printed and how it ended.
pub async fn run(host: &Host, line: &str, dir: &str) -> Result<(String, ExitStatus), Problem> {
    let mut tree = Tree::start(host, system::model_shell(line), dir, &Env::new())?;
    drop(tree.child.stdin.take());
    let (lines, mut heard) = unbounded_channel();
    let errors = lines.clone();
    forward(tree.child.stdout.take(), move |line| {
        let _ = lines.send(line);
    });
    forward(tree.child.stderr.take(), move |line| {
        let _ = errors.send(line);
    });
    let (mut printed, mut size) = (Vec::new(), 0);
    let mut keep = |line: String| {
        if size < KEPT {
            size += line.len();
            printed.push(line);
        }
    };
    let over = async {
        loop {
            tokio::select! {
                Some(line) = heard.recv() => keep(line),
                status = tree.child.wait() => break status,
            }
        }
    };
    let Ok(status) = timeout(Duration::from_secs(MINUTES * 60), over).await else {
        let printed = printed.join("\n");
        return Err(Problem::said(format!("[Stopped, because it was not over after {MINUTES} minutes. It printed:]\n{printed}")));
    };
    tree.group.release();
    // A program it opened holds on to the pipes for as long as it runs.
    let rest = async {
        while let Some(line) = heard.recv().await {
            keep(line);
        }
    };
    let _ = timeout(LAST, rest).await;
    Ok((printed.join("\n"), status?))
}

/// The shell a program runs under. Killing only that would leave the program running.
struct Tree {
    child: Child,
    group: Group,
    #[cfg(windows)]
    _drive: Option<system::Drive>,
}

impl Tree {
    fn start(host: &Host, mut command: Command, dir: &str, env: &Env) -> Result<Self, Problem> {
        if let Some(path) = &host.path {
            command.env("PATH", path);
        }
        #[cfg(target_os = "linux")]
        system::leave_appimage(&mut command, host.path.as_deref());
        #[cfg(windows)]
        let drive = system::Drive::instead_of(dir, &command)?;
        #[cfg(windows)]
        let dir = drive.as_ref().map_or(dir, |drive| &drive.root);
        let child = command
            .envs(env.iter().map(|(name, value)| (name, value)))
            // What a command prints goes to the model, so the password of the page stays here.
            .env_remove("GOOSE_PASSWORD")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let group = Group::of(&child)?;
        Ok(Tree {
            child,
            group,
            #[cfg(windows)]
            _drive: drive,
        })
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        // Once somebody waited for its end, the number may belong to another program.
        if self.child.id().is_some() {
            self.group.end();
        }
    }
}

fn writer(pipe: Option<ChildStdin>) -> UnboundedSender<String> {
    let (input, mut lines) = unbounded_channel::<String>();
    let mut pipe = pipe.expect("stdin is piped");
    tokio::spawn(async move {
        while let Some(line) = lines.recv().await {
            if pipe.write_all(format!("{line}\n").as_bytes()).await.is_err() {
                break;
            }
        }
    });
    input
}

fn forward(pipe: Option<impl AsyncRead + Send + Unpin + 'static>, mut hear: impl FnMut(String) + Send + 'static) {
    let mut pipe = BufReader::new(pipe.expect("stdout and stderr are piped"));
    tokio::spawn(async move {
        let mut bytes = Vec::new();
        while pipe.read_until(b'\n', &mut bytes).await.is_ok_and(|n| n > 0) {
            let line = String::from_utf8_lossy(&bytes);
            hear(line.trim_end_matches(['\r', '\n']).into());
            bytes.clear();
        }
    });
}
