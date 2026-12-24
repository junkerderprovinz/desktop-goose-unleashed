use std::process::{ExitStatus, Stdio};

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::host::Host;
use crate::problem::Problem;
use crate::system;

pub type Env = Vec<(String, String)>;

/// A program that talks in lines. Dropping it ends it and everything it started.
pub struct Program {
    _tree: Tree,
    input: UnboundedSender<String>,
    lines: UnboundedReceiver<String>,
}

impl Program {
    /// Starts an agent or a tool server. What it writes to stderr goes to the log.
    pub fn start(host: &Host, line: &str, dir: &str, env: &Env) -> Result<Self, Problem> {
        let mut tree = Tree::start(host, system::shell(line, env), dir, env)?;
        let (lines, heard) = unbounded_channel();
        forward(tree.0.stdout.take(), move |line| {
            let _ = lines.send(line);
        });
        forward(tree.0.stderr.take(), |line| eprintln!("{line}"));
        Ok(Program { input: writer(tree.0.stdin.take()), lines: heard, _tree: tree })
    }

    pub fn send(&self, line: String) {
        // A program that quit early has closed the pipe, and its end already tells.
        let _ = self.input.send(line);
    }

    /// The next line it prints, or nothing once it is over.
    pub async fn next(&mut self) -> Option<String> {
        self.lines.recv().await
    }
}

/// Runs a command of a model and returns what it printed and how it ended.
pub async fn run(host: &Host, line: &str, dir: &str) -> Result<(String, ExitStatus), Problem> {
    let mut tree = Tree::start(host, system::model_shell(line), dir, &Env::new())?;
    drop(tree.0.stdin.take());
    let (lines, mut heard) = unbounded_channel();
    let errors = lines.clone();
    forward(tree.0.stdout.take(), move |line| {
        let _ = lines.send(line);
    });
    forward(tree.0.stderr.take(), move |line| {
        let _ = errors.send(line);
    });
    let mut printed = Vec::new();
    while let Some(line) = heard.recv().await {
        printed.push(line);
    }
    Ok((printed.join("\n"), tree.0.wait().await?))
}

/// The shell a program runs under. Killing only that would leave the program running.
struct Tree(Child);

impl Tree {
    fn start(host: &Host, mut command: Command, dir: &str, env: &Env) -> Result<Self, Problem> {
        if let Some(path) = &host.path {
            command.env("PATH", path);
        }
        #[cfg(target_os = "linux")]
        system::leave_appimage(&mut command, host.path.as_deref());
        let child = command
            .envs(env.iter().map(|(name, value)| (name, value)))
            // What a command prints goes to the model, so the password of the page stays here.
            .env_remove("GOOSE_PASSWORD")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok(Tree(child))
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        if let (Some(pid), Ok(None)) = (self.0.id(), self.0.try_wait()) {
            system::kill_tree(pid);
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
