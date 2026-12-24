//! What the page needs from this computer to run an agent: programs, web requests, files and keys.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::system;

const SERVICE: &str = "Desktop Goose Unleashed";

struct Program {
    pid: u32,
    stdin: Option<ChildStdin>,
}

#[derive(Default)]
pub struct Programs {
    running: Arc<Mutex<HashMap<String, Program>>>,
}

#[derive(Serialize, Clone)]
struct Event {
    run: String,
    kind: &'static str,
    text: String,
    code: Option<i32>,
}

#[derive(Serialize)]
pub struct Place {
    dir: String,
    about: String,
    windows: bool,
}

#[derive(Serialize)]
pub struct Reply {
    status: u16,
    headers: HashMap<String, String>,
    text: String,
}

fn text<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Makes the folder the agent works in. A bare name lands in the user's home.
#[tauri::command(async)]
pub fn prepare(app: AppHandle, folder: String) -> Result<Place, String> {
    let name = if folder.trim().is_empty() { "goose-work" } else { folder.trim() };
    let dir: PathBuf = app.path().home_dir().map_err(text)?.join(name);
    std::fs::create_dir_all(&dir).map_err(text)?;
    Ok(Place { about: system::describe(&dir), dir: dir.display().to_string(), windows: cfg!(windows) })
}

#[tauri::command(async)]
pub fn program_start(
    app: AppHandle,
    programs: State<Programs>,
    run: String,
    line: String,
    dir: String,
    env: HashMap<String, String>,
    shell: bool,
) -> Result<(), String> {
    let mut child = command(&line, shell, &env)
        .current_dir(dir)
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(text)?;
    let out = forward(app.clone(), run.clone(), "line", child.stdout.take().unwrap());
    let err = forward(app.clone(), run.clone(), "err", child.stderr.take().unwrap());
    let program = Program { pid: child.id(), stdin: child.stdin.take() };
    programs.running.lock().unwrap().insert(run.clone(), program);
    let running = programs.running.clone();
    thread::spawn(move || {
        let code = wait(&mut child);
        running.lock().unwrap().remove(&run);
        let _ = (out.join(), err.join());
        let _ = app.emit("program", Event { run, kind: "exit", text: String::new(), code });
    });
    Ok(())
}

#[tauri::command(async)]
pub fn program_send(programs: State<Programs>, run: String, text: String) -> Result<(), String> {
    let mut running = programs.running.lock().unwrap();
    let pipe = running.get_mut(&run).and_then(|p| p.stdin.as_mut()).ok_or("not running")?;
    writeln!(pipe, "{text}").and_then(|_| pipe.flush()).map_err(|e| e.to_string())
}

/// Closing stdin lets a program finish and exit on its own.
#[tauri::command]
pub fn program_close(programs: State<Programs>, run: String) {
    if let Some(program) = programs.running.lock().unwrap().get_mut(&run) {
        program.stdin = None;
    }
}

#[tauri::command(async)]
pub fn program_stop(programs: State<Programs>, run: String) {
    if let Some(program) = programs.running.lock().unwrap().get(&run) {
        kill_tree(program.pid);
    }
}

pub fn stop_all(programs: &Programs) {
    programs.running.lock().unwrap().values().for_each(|p| kill_tree(p.pid));
}

#[tauri::command(async)]
pub fn request(url: String, method: String, headers: HashMap<String, String>, body: Option<String>) -> Result<Reply, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .allow_non_standard_methods(true)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut request = ureq::http::Request::builder().method(method.as_str()).uri(&url);
    for (name, value) in &headers {
        request = request.header(name, value);
    }
    let mut response = agent.run(request.body(body.unwrap_or_default()).map_err(text)?).map_err(text)?;
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_string())))
        .collect();
    Ok(Reply { status: response.status().as_u16(), headers, text: response.body_mut().read_to_string().map_err(text)? })
}

#[tauri::command(async)]
pub fn read_text(path: String) -> Result<String, String> {
    std::fs::read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).map_err(text)
}

#[tauri::command(async)]
pub fn write_text(path: String, text: String) -> Result<(), String> {
    if let Some(parent) = Path::new(&path).parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn real_path(path: String) -> Option<String> {
    std::fs::canonicalize(path).ok().map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn list_folder(path: String) -> Result<Vec<String>, String> {
    let entries = std::fs::read_dir(path).map_err(text)?;
    Ok(entries
        .flatten()
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() { name + "/" } else { name }
        })
        .collect())
}

#[tauri::command(async)]
pub fn secret_get(id: String) -> Result<Option<String>, String> {
    match keyring::Entry::new(SERVICE, &id).map_err(text)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(text(e)),
    }
}

/// An empty value forgets the key.
#[tauri::command(async)]
pub fn secret_set(id: String, value: String) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, &id).map_err(text)?;
    if !value.is_empty() {
        return entry.set_password(&value).map_err(text);
    }
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(text(e)),
    }
}

fn forward(app: AppHandle, run: String, kind: &'static str, pipe: impl Read + Send + 'static) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut pipe = BufReader::new(pipe);
        let mut bytes = Vec::new();
        while pipe.read_until(b'\n', &mut bytes).is_ok_and(|n| n > 0) {
            let text = String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']).to_string();
            let _ = app.emit("program", Event { run: run.clone(), kind, text, code: None });
            bytes.clear();
        }
    })
}

fn wait(child: &mut Child) -> Option<i32> {
    child.wait().ok().and_then(|status| status.code())
}

// The program runs under a shell, and killing only the shell would leave the program running.
#[cfg(windows)]
fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(0x0800_0000).status();
}

#[cfg(unix)]
fn kill_tree(pid: u32) {
    // flatpak-spawn hands SIGINT on to everything it started outside, any other signal only to the shell there.
    let signal = if sandboxed() { "-INT" } else { "-TERM" };
    let _ = Command::new("kill").args([signal, "--", &format!("-{pid}")]).status();
}

#[cfg(windows)]
fn command(line: &str, shell: bool, _env: &HashMap<String, String>) -> Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new(if shell { "powershell" } else { "cmd" });
    if shell {
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", line]);
    } else {
        cmd.arg("/C").raw_arg(line);
    }
    cmd.creation_flags(0x0800_0000);
    cmd
}

#[cfg(unix)]
fn command(line: &str, _shell: bool, env: &HashMap<String, String>) -> Command {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new("sh");
    #[cfg(target_os = "linux")]
    leave_appimage(&mut cmd);
    cmd.process_group(0);
    if !sandboxed() {
        cmd.arg("-c").arg(line);
        return cmd;
    }
    let names = env.keys().map(String::as_str).chain(["PATH"]);
    cmd.args(["-c", OUTSIDE, line]).args(names);
    cmd
}

// Runs $0 outside the Flatpak with the variables named after it. They go over a pipe,
// because everybody on the computer may read the arguments of a program.
#[cfg(unix)]
const OUTSIDE: &str = r#"exec 4<&0
for name; do printf '%s=%s\0' "$name" "$(printenv "$name")"; done |
flatpak-spawn --host --watch-bus --env-fd=3 --directory="$PWD" sh -c "$0" 3<&0 <&4 4<&-"#;

/// Whether this is a Flatpak, where the programs of the user are out of reach without flatpak-spawn.
#[cfg(unix)]
pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// An AppImage points its own process at the libraries it brings along, and with those most
/// programs of the system would not run.
#[cfg(target_os = "linux")]
pub fn leave_appimage(cmd: &mut Command) {
    const OWN: &[&str] = &[
        "PYTHONHOME", "PYTHONPATH", "PYTHONDONTWRITEBYTECODE", "PERLLIB", "LD_LIBRARY_PATH", "QT_PLUGIN_PATH",
        "GSETTINGS_SCHEMA_DIR", "GIO_MODULE_DIR", "GI_TYPELIB_PATH", "GDK_PIXBUF_MODULE_FILE", "GDK_BACKEND",
    ];
    let Some(mount) = std::env::var_os("APPDIR") else { return };
    for (name, _) in std::env::vars_os() {
        let said = name.to_string_lossy();
        if OWN.contains(&&*said) || said.starts_with("GTK_") || said.starts_with("GST_") {
            cmd.env_remove(&name);
        }
    }
    for list in ["PATH", "XDG_DATA_DIRS"] {
        let Some(paths) = std::env::var_os(list) else { continue };
        let others = std::env::split_paths(&paths).filter(|p| !p.starts_with(&mount));
        if let Ok(others) = std::env::join_paths(others) {
            cmd.env(list, others);
        }
    }
}

/// An app started from the dock or a menu gets a bare PATH, and agents installed with
/// Homebrew, npm or nvm are only on the one the login shell sets.
#[cfg(unix)]
pub fn adopt_path() {
    const MARK: &str = "goose-path:";
    let print = format!("printf '\n{MARK}%s\n' \"$PATH\"");
    let mut login = if sandboxed() {
        // In a Flatpak SHELL names the one inside, so the list of users has to say which is the user's.
        let mut cmd = Command::new("flatpak-spawn");
        cmd.args(["--host", "sh", "-c", r#"exec "$(getent passwd "$(id -un)" | cut -d: -f7)" "$@""#, "sh"]);
        cmd
    } else {
        Command::new(std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into()))
    };
    #[cfg(target_os = "linux")]
    leave_appimage(&mut login);
    let Ok(out) = login.args(["-ilc", &print]).stdin(Stdio::null()).stderr(Stdio::null()).output() else { return };
    let said = String::from_utf8_lossy(&out.stdout);
    if let Some(path) = said.lines().find_map(|l| l.strip_prefix(MARK)).filter(|p| !p.is_empty()) {
        // The tools of a Flatpak itself are in /usr/bin, which not every system has.
        let own = if sandboxed() { ":/usr/bin" } else { "" };
        std::env::set_var("PATH", format!("{path}{own}"));
    }
}
