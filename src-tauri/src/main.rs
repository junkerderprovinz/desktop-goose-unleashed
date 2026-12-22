#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

#[cfg(windows)]
mod front;
mod system;

// The agent talks stream-json on stdin and stdout and asks before every action it takes.
// User settings are left out so that no hook of the user's can approve an action unseen.
const AGENT_ARGS: &str = "-p --input-format stream-json --output-format stream-json \
    --verbose --permission-mode default --permission-prompt-tool stdio --setting-sources project,local \
    --append-system-prompt-file .goose-system.md";

// Windows of one app share a browser process only when they ask for the same arguments,
// so this repeats the line of the main window in tauri.conf.json.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --autoplay-policy=no-user-gesture-required";

#[derive(Deserialize, Serialize, Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

#[derive(Default)]
struct Hits(Mutex<Vec<Rect>>);

#[derive(Default)]
struct Agent {
    run: AtomicU64,
    child: Mutex<Option<Child>>,
    stdin: Mutex<Option<ChildStdin>>,
}

#[derive(Serialize, Clone)]
struct Line {
    run: u64,
    line: String,
}

#[derive(Serialize)]
struct Started {
    run: u64,
    dir: String,
}

#[tauri::command]
fn set_hit_rects(rects: Vec<Rect>, hits: State<Hits>) {
    *hits.0.lock().unwrap() = rects;
}

#[tauri::command]
fn agent_start(app: AppHandle, agent: State<Agent>, command: String) -> Result<Started, String> {
    stop(&agent);
    let dir = work_dir().map_err(|e| e.to_string())?;
    std::fs::write(dir.join(".goose-system.md"), system::describe(&dir)).map_err(|e| e.to_string())?;
    let line = std::env::var("GOOSE_AGENT").unwrap_or_else(|_| format!("{command} {AGENT_ARGS}"));
    let mut child = shell(&line)
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let run = agent.run.fetch_add(1, Ordering::SeqCst) + 1;
    forward(app.clone(), run, "agent-line", child.stdout.take().unwrap());
    forward(app, run, "agent-stderr", child.stderr.take().unwrap());
    *agent.stdin.lock().unwrap() = child.stdin.take();
    *agent.child.lock().unwrap() = Some(child);
    Ok(Started {
        run,
        dir: dir.display().to_string(),
    })
}

#[tauri::command]
fn agent_send(line: String, agent: State<Agent>) -> Result<(), String> {
    let mut stdin = agent.stdin.lock().unwrap();
    let pipe = stdin.as_mut().ok_or("the agent is not running")?;
    writeln!(pipe, "{line}").and_then(|_| pipe.flush()).map_err(|e| e.to_string())
}

// Closing stdin lets the agent finish its turn and exit on its own.
#[tauri::command]
fn agent_close(agent: State<Agent>) {
    agent.stdin.lock().unwrap().take();
}

#[tauri::command]
fn agent_stop(agent: State<Agent>) {
    stop(&agent);
}

// Async, because creating a window inside a synchronous command blocks the event loop on Windows.
#[tauri::command]
async fn open_settings(app: AppHandle, title: String) -> Result<(), String> {
    if let Some(window) = app.get_webview_window("settings") {
        return window.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, "settings", WebviewUrl::App("settings/index.html".into()))
        .title(title)
        .inner_size(960.0, 760.0)
        .min_inner_size(420.0, 480.0)
        .center()
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// Asks a command line agent for its version, which shows that it is installed and starts.
#[tauri::command]
async fn probe(command: String) -> Result<String, String> {
    let mut child = shell(&format!("{command} --version"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let started = Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if started.elapsed() > Duration::from_secs(15) {
            kill_tree(&mut child);
            return Err("timeout".into());
        }
        thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&output.stdout);
    match text.lines().next() {
        Some(version) if output.status.success() => Ok(version.trim().to_string()),
        _ => Err("no version".into()),
    }
}

#[derive(Serialize)]
struct Front {
    id: i64,
    #[serde(flatten)]
    rect: Rect,
}

#[tauri::command]
fn front_window(window: WebviewWindow) -> Option<Front> {
    #[cfg(windows)]
    return front::find().map(|(id, rect)| {
        let scale = window.scale_factor().unwrap_or(1.0);
        let rect = Rect { x: rect.x / scale, y: rect.y / scale, w: rect.w / scale, h: rect.h / scale };
        Front { id, rect }
    });
    #[cfg(not(windows))]
    {
        let _ = window;
        None
    }
}

#[tauri::command]
fn move_window(id: i64, x: i32) {
    #[cfg(windows)]
    front::shift(id, x);
    #[cfg(not(windows))]
    let _ = (id, x);
}

#[tauri::command]
fn quit(app: AppHandle, agent: State<Agent>) {
    stop(&agent);
    app.exit(0);
}

fn stop(agent: &Agent) {
    agent.stdin.lock().unwrap().take();
    if let Some(mut child) = agent.child.lock().unwrap().take() {
        kill_tree(&mut child);
    }
}

// The agent runs under a shell, and killing only the shell would leave the agent running.
#[cfg(windows)]
fn kill_tree(child: &mut Child) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/PID", &child.id().to_string(), "/T", "/F"])
        .creation_flags(0x0800_0000)
        .status();
    let _ = child.wait();
}

#[cfg(not(windows))]
fn kill_tree(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn forward(app: AppHandle, run: u64, event: &'static str, pipe: impl std::io::Read + Send + 'static) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(Result::ok) {
            let _ = app.emit(event, Line { run, line });
        }
        if event == "agent-line" {
            let _ = app.emit("agent-exit", Line { run, line: String::new() });
        }
    });
}

// Whatever the agent writes stays next to the program, in a folder of its own.
fn work_dir() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().unwrap_or(Path::new(".")).join("goose-work");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn shell(line: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").raw_arg(line).creation_flags(0x0800_0000);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(line);
        cmd
    }
}

// The window covers the whole screen and lets every click through, except where the page
// says something of its own is drawn there, such as the goose or its panel.
fn watch_cursor(app: AppHandle) {
    let window = app.get_webview_window("main").unwrap();
    thread::spawn(move || {
        let mut ignoring = true;
        loop {
            thread::sleep(Duration::from_millis(16));
            let (Ok(cursor), Ok(origin)) = (window.cursor_position(), window.outer_position()) else {
                continue;
            };
            let scale = window.scale_factor().unwrap_or(1.0);
            let x = (cursor.x - origin.x as f64) / scale;
            let y = (cursor.y - origin.y as f64) / scale;
            let over = app.state::<Hits>().0.lock().unwrap().iter().any(|r| r.contains(x, y));
            if over == ignoring {
                ignoring = !over;
                let _ = window.set_ignore_cursor_events(ignoring);
            }
        }
    });
}

fn main() {
    tauri::Builder::default()
        .manage(Hits::default())
        .manage(Agent::default())
        .invoke_handler(tauri::generate_handler![
            set_hit_rects,
            agent_start,
            agent_send,
            agent_close,
            agent_stop,
            open_settings,
            probe,
            front_window,
            move_window,
            quit
        ])
        .setup(|app| {
            let window = app.get_webview_window("main").unwrap();
            if let Some(monitor) = window.primary_monitor()? {
                window.set_position(*monitor.position())?;
                window.set_size(*monitor.size())?;
            }
            window.set_ignore_cursor_events(true)?;
            window.show()?;
            watch_cursor(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start");
}
