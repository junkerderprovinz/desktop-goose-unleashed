use std::ffi::OsString;
use std::path::{Path, PathBuf};

use sysinfo::System;
use tokio::process::Command;

use crate::host::{Host, Seat};
use crate::program::Env;

// Tools worth telling the agent about, so it reaches for what is installed instead of guessing.
const TOOLS: &[&str] = &[
    "pwsh",
    "powershell",
    "cmd",
    "bash",
    "sh",
    "zsh",
    "wsl",
    "winget",
    "choco",
    "scoop",
    "brew",
    "apt",
    "apk",
    "dnf",
    "pacman",
    "git",
    "gh",
    "node",
    "npm",
    "python",
    "python3",
    "pip",
    "pip3",
    "cargo",
    "go",
    "java",
    "dotnet",
    "docker",
    "podman",
    "kubectl",
    "systemctl",
    "ssh",
    "rsync",
    "curl",
    "wget",
    "ffmpeg",
    "7z",
    "code",
    "zfs",
    "btrfs",
    "smartctl",
];

/// Describes the machine to work on, in the words a brain reads before every task. An agent runs right there, but a
/// model may be `far` away.
pub fn describe(host: &Host, work: &Path, far: bool) -> String {
    let (role, machine) = match (host.seat, far) {
        (Seat::Server, false) => ("You are a helper on a server, and the user gives you tasks from a web page.", "This machine"),
        (Seat::Desk, false) => ("You are a desktop helper and act on the computer the user is sitting at.", "This computer"),
        (Seat::Server, true) => (
            "You are a helper for a server, and the user gives you tasks from a web page. You may run on another machine \
             yourself and reach that server only through the tools you were given for it.",
            "The server",
        ),
        (Seat::Desk, true) => (
            "You are a desktop helper for the computer the user is sitting at. You may run on another machine yourself \
             and reach that computer only through the tools you were given for it.",
            "The user's computer",
        ),
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let tools = tools(host);
    let mut lines = vec![
        format!(
            "{role} Prefer the native tools of {} system and say plainly what a command will change.",
            if far { "its" } else { "this" }
        ),
        String::new(),
        format!("## {machine}"),
        format!("- System: {}", name()),
        format!("- Architecture: {}, {threads} CPU threads, {} GB memory", std::env::consts::ARCH, gigabytes(memory())),
        format!("- Host name: {}", System::host_name().unwrap_or_default()),
        format!("- User: {}", whoami::username().unwrap_or_default()),
        format!("- Work folder: {}", work.display()),
        format!("- Shell for commands: {}", shell_name(&tools)),
        format!("- Disks: {}", disks(host.seat).join(", ")),
        format!("- Installed tools: {}", tools.join(", ")),
    ];
    if let Some(home) = std::env::home_dir().filter(|_| host.seat == Seat::Desk) {
        lines.push(format!("- Home folder: {}", home.display()));
    }
    if let Some(container) = container() {
        let reach = if Path::new("/var/run/docker.sock").exists() {
            "The Docker socket is mounted, so `docker` reaches the host and its other containers."
        } else {
            "Nothing of the host is mounted beyond what the container was given."
        };
        let inside = if far { "Your tools" } else { "You" };
        lines.push(format!("- {inside} run inside a {container} container and see only the container, not the host. {reach}"));
    }
    lines.join("\n") + "\n"
}

#[cfg(not(target_os = "linux"))]
fn name() -> String {
    let name = System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into());
    format!("{name}, build {}", System::kernel_version().unwrap_or_default())
}

#[cfg(target_os = "linux")]
fn name() -> String {
    let field = |file: &Path, name: &str| {
        std::fs::read_to_string(file).ok()?.lines().find_map(|l| {
            let value = l.trim().strip_prefix(name)?.trim_matches('"');
            Some(value.to_string())
        })
    };
    let pretty = field(&outside(Path::new("/etc/os-release")), "PRETTY_NAME=").unwrap_or_else(|| "Linux".into());
    match field(Path::new("/etc/unraid-version"), "version=") {
        Some(version) => format!("Unraid {version} ({pretty})"),
        None => pretty,
    }
}

fn memory() -> u64 {
    let Ok(mut system) = System::new() else {
        return 0;
    };
    system.refresh_memory();
    system.total_memory()
}

fn gigabytes(bytes: u64) -> u64 {
    (bytes as f64 / 1e9).round() as u64
}

fn container() -> Option<&'static str> {
    let groups = std::fs::read_to_string("/proc/1/cgroup").unwrap_or_default();
    let docker = ["docker", "containerd", "kubepods"];
    if Path::new("/.dockerenv").exists() || docker.iter().any(|d| groups.contains(d)) {
        Some("Docker")
    } else if Path::new("/run/.containerenv").exists() {
        Some("Podman")
    } else {
        None
    }
}

// Free space per file system, each named once by the first of the folders that lives on it.
fn disks(seat: Seat) -> Vec<String> {
    let mut places: Vec<PathBuf> = match seat {
        Seat::Desk if cfg!(windows) => ('A'..='Z').map(|c| format!("{c}:\\").into()).collect(),
        _ if cfg!(windows) => vec![r"C:\".into()],
        _ => vec!["/".into(), "/mnt/user".into(), "/mnt/cache".into()],
    };
    places.extend(std::env::home_dir());
    let mut seen = Vec::new();
    places
        .iter()
        .filter_map(|dir| {
            let disk = fs4::statvfs(dir).ok()?;
            // With every change of a number here a local model has to read everything again.
            let (free, all) = (gigabytes(disk.available_space()), gigabytes(disk.total_space()));
            let free = if free < 20 { free } else { free / 10 * 10 };
            let room = format!("about {free} of {all} GB free");
            // The folders of one file system can have device numbers of their own, but they share its space.
            let drive = dir.components().next().filter(|_| cfg!(windows));
            let own = drive.map_or_else(|| room.clone(), |drive| drive.as_os_str().to_string_lossy().into_owned());
            if seen.contains(&own) {
                return None;
            }
            seen.push(own);
            Some(format!("{} {room}", dir.display()))
        })
        .collect()
}

fn shell_name(tools: &[&str]) -> String {
    if !cfg!(windows) {
        return "/bin/sh".into();
    }
    let newer = if tools.contains(&"pwsh") { ", PowerShell 7 is there as pwsh" } else { "" };
    format!("Windows PowerShell 5.1{newer}")
}

fn tools(host: &Host) -> Vec<&'static str> {
    let path = host.path.clone().or_else(|| std::env::var_os("PATH"));
    let folders: Vec<PathBuf> = std::env::split_paths(&path.unwrap_or_default()).map(|dir| outside(&dir)).collect();
    let endings: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat"] } else { &[""] };
    let there = |tool: &str| {
        let names = endings.iter().map(|ending| format!("{tool}{ending}"));
        names.into_iter().any(|name| folders.iter().any(|dir| dir.join(&name).is_file()))
    };
    TOOLS.iter().copied().filter(|tool| there(tool)).collect()
}

/// Whether a word means the same to every shell with and without quotes. A tilde in front is for the shell.
fn plain(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| c.is_alphanumeric() || "_-./:=@,+~".contains(c))
}

#[cfg(windows)]
pub use windows::*;

#[cfg(windows)]
mod windows {
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::process::Stdio;
    use std::ptr::null;
    use std::sync::{LazyLock, Mutex};

    use regex::Regex;
    use tokio::process::Child;
    use windows_sys::Win32::Storage::FileSystem::{DDD_REMOVE_DEFINITION, DefineDosDeviceW, GetLogicalDrives};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
    };

    use super::*;

    /// The shell that starts agents.
    pub fn shell(line: &str, _env: &Env) -> Command {
        let mut command = hidden("cmd");
        command.raw_arg(format!("/d /s /c \"{line}\""));
        command
    }

    /// Starts a tool server.
    pub fn program(command: &str, args: &[String], env: &Env) -> Command {
        match args {
            [flag, words @ ..] if command == "cmd" && flag == "/c" => {
                let words: Vec<String> = words.iter().map(|word| quoted(word)).collect();
                shell(&words.join(" "), env)
            }
            _ => {
                let mut command = hidden(command);
                command.args(args);
                command
            }
        }
    }

    // Two quotes are one for the program, and cmd still takes what follows for quoted.
    fn quoted(word: &str) -> String {
        static ENDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(\\*)("|$)"#).unwrap());
        if plain(word) { word.into() } else { format!("\"{}\"", ENDS.replace_all(word, "$1$1$2$2")) }
    }

    /// The shell a model gives its commands to.
    pub fn model_shell(line: &str) -> Command {
        let line = format!("[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false); {line}");
        let mut command = hidden("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-Command", &line]);
        command
    }

    fn hidden(program: &str) -> Command {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    /// A program with everything it starts. Windows ends them all when this is dropped, or when the goose herself is
    /// ended. The ids of the parents do not lead to them, because some of those are over before their children.
    pub struct Group {
        job: OwnedHandle,
        pid: Option<u32>,
        released: bool,
    }

    impl Group {
        pub fn of(child: &Child) -> io::Result<Self> {
            let job = unsafe { CreateJobObjectW(null(), null()) };
            if job.is_null() {
                return Err(io::Error::last_os_error());
            }
            let group = Group { job: unsafe { OwnedHandle::from_raw_handle(job) }, pid: child.id(), released: false };
            group.limit(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE);
            if let Some(process) = child.raw_handle() {
                // This fails only for a program that is over already.
                unsafe { AssignProcessToJobObject(job, process) };
            }
            Ok(group)
        }

        fn limit(&self, flags: JOB_OBJECT_LIMIT) {
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = flags;
            let size = size_of_val(&limits) as u32;
            unsafe {
                SetInformationJobObject(self.job.as_raw_handle(), JobObjectExtendedLimitInformation, (&raw const limits).cast(), size)
            };
        }

        /// Lets go of what it opened, so that only its own programs end with it.
        pub fn release(&mut self) {
            self.limit(0);
            self.released = true;
        }

        pub fn end(&self) {
            if let Some(pid) = self.pid.filter(|_| self.released) {
                let _ = hidden("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            }
        }
    }

    /// A letter for a folder on a share for as long as a program needs it, because cmd does not work in such a folder.
    pub struct Drive {
        pub root: String,
    }

    impl Drive {
        pub fn instead_of(dir: &str, command: &Command) -> io::Result<Option<Self>> {
            static CHOOSING: Mutex<()> = Mutex::new(());
            if !dir.starts_with(r"\\") || command.as_std().get_program() != "cmd" {
                return Ok(None);
            }
            let _alone = CHOOSING.lock().unwrap();
            let taken = unsafe { GetLogicalDrives() };
            let free = (b'D'..=b'Z').rev().find(|letter| taken & (1 << (letter - b'A')) == 0);
            let drive = Drive { root: format!("{}:\\", char::from(free.ok_or(io::ErrorKind::ResourceBusy)?)) };
            if unsafe { DefineDosDeviceW(0, drive.name().as_ptr(), wide(dir.trim_end_matches('\\')).as_ptr()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Some(drive))
        }

        fn name(&self) -> Vec<u16> {
            wide(self.root.trim_end_matches('\\'))
        }
    }

    impl Drop for Drive {
        fn drop(&mut self) {
            unsafe { DefineDosDeviceW(DDD_REMOVE_DEFINITION, self.name().as_ptr(), null()) };
        }
    }

    fn wide(text: &str) -> Vec<u16> {
        std::ffi::OsStr::new(text).encode_wide().chain([0]).collect()
    }

    pub fn login_path() -> Option<OsString> {
        None
    }
}

#[cfg(not(target_os = "linux"))]
fn outside(path: &Path) -> PathBuf {
    path.into()
}

#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use std::io::{BufRead, BufReader};
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use nix::sys::signal::{Signal, killpg};
    use nix::unistd::Pid;
    use tokio::process::Child;

    use super::*;

    /// The shell that starts agents.
    pub fn shell(line: &str, env: &Env) -> Command {
        let mut command = Command::new("sh");
        command.process_group(0);
        if sandboxed() {
            let names = env.iter().map(|(name, _)| name.as_str());
            command.args(["-c", OUTSIDE, line]).args(names).arg("PATH");
        } else {
            command.args(["-c", line]);
        }
        command
    }

    /// Starts a tool server.
    pub fn program(command: &str, args: &[String], env: &Env) -> Command {
        let words: Vec<String> = std::iter::once(command).chain(args.iter().map(String::as_str)).map(quoted).collect();
        shell(&words.join(" "), env)
    }

    fn quoted(word: &str) -> String {
        if plain(word) { word.into() } else { format!("'{}'", word.replace('\'', r"'\''")) }
    }

    /// The shell a model gives its commands to.
    pub fn model_shell(line: &str) -> Command {
        shell(line, &Env::new())
    }

    /// A program with everything it starts, as long as that stays in its group.
    pub struct Group(Option<Pid>);

    impl Group {
        pub fn of(child: &Child) -> std::io::Result<Self> {
            Ok(Group(child.id().map(|pid| Pid::from_raw(pid as i32))))
        }

        /// Nothing holds on to what has left the group.
        pub fn release(&mut self) {}

        pub fn end(&self) {
            let Some(group) = self.0 else { return };
            // flatpak-spawn hands SIGINT on to everything it started outside, any other signal only
            // to the shell there.
            let signal = if sandboxed() { Signal::SIGINT } else { Signal::SIGTERM };
            let _ = killpg(group, signal);
            tokio::spawn(async move {
                tokio::time::sleep(HINT).await;
                let _ = killpg(group, Signal::SIGKILL);
            });
        }
    }

    /// How long a program may take to end once it was told to.
    const HINT: Duration = Duration::from_secs(3);

    // Runs $0 outside the Flatpak with the variables named after it. They go over a pipe,
    // because everybody on the computer may read the arguments of a program.
    const OUTSIDE: &str = r#"exec 4<&0
for name; do printf '%s=%s\0' "$name" "$(printenv "$name")"; done |
flatpak-spawn --host --watch-bus --env-fd=3 --directory="$PWD" sh -c "$0" 3<&0 <&4 4<&-"#;

    /// Whether this is a Flatpak, where the user's programs are out of reach without
    /// flatpak-spawn.
    fn sandboxed() -> bool {
        Path::new("/.flatpak-info").exists()
    }

    const MARK: &str = "goose-path:";
    /// How long the start files of the login shell may take.
    const PATIENCE: Duration = Duration::from_secs(10);

    /// The PATH of the login shell. An app started from the dock or a menu gets a bare one, and
    /// agents installed with Homebrew, npm or nvm are not on that.
    pub fn login_path() -> Option<OsString> {
        let mut login = if sandboxed() {
            // SHELL names the one inside, so the list of users has to say which is the user's.
            let own = r#"exec "$(getent passwd "$(id -un)" | cut -d: -f7)" "$@""#;
            let mut command = Command::new("flatpak-spawn");
            command.args(["--host", "--watch-bus", "sh", "-c", own, "sh"]);
            command
        } else {
            Command::new(std::env::var_os("SHELL").unwrap_or_else(|| "/bin/sh".into()))
        };
        #[cfg(target_os = "linux")]
        leave_appimage(&mut login, None);
        let print = format!("printf '\n{MARK}%s\n' \"$PATH\"");
        let path = marked(login.as_std_mut().args(["-ilc", &print]), PATIENCE)?;
        // The tools of a Flatpak itself are in /usr/bin, which not every system has.
        let own = if sandboxed() { ":/usr/bin" } else { "" };
        (!path.is_empty()).then(|| format!("{path}{own}").into())
    }

    /// What a shell prints behind the mark. Its output has no end while something a start file
    /// left running holds on to it, so nobody waits for that.
    fn marked(shell: &mut std::process::Command, patience: Duration) -> Option<String> {
        let mut shell = shell.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        let lines = BufReader::new(shell.stdout.take()?).split(b'\n');
        let (tell, heard) = mpsc::channel();
        thread::spawn(move || {
            let found = lines.map_while(Result::ok).find_map(|line| Some(String::from_utf8_lossy(&line).strip_prefix(MARK)?.to_string()));
            let _ = tell.send(found);
        });
        let found = heard.recv_timeout(patience);
        if found.is_err() {
            let _ = shell.kill();
        }
        thread::spawn(move || shell.wait());
        found.ok()?
    }

    /// A Flatpak sees the system it runs on under /run/host.
    #[cfg(target_os = "linux")]
    pub(super) fn outside(path: &Path) -> PathBuf {
        let own = path.starts_with("/usr") || path.starts_with("/etc");
        match path.strip_prefix("/") {
            Ok(rest) if own && sandboxed() => Path::new("/run/host").join(rest),
            _ => path.into(),
        }
    }

    /// An AppImage points its own process at the libraries it brings along, and with those most
    /// programs of the system would not run.
    #[cfg(target_os = "linux")]
    pub fn leave_appimage(command: &mut Command, path: Option<&std::ffi::OsStr>) {
        const OWN: &[&str] = &[
            "PYTHONHOME",
            "PYTHONPATH",
            "PYTHONDONTWRITEBYTECODE",
            "PERLLIB",
            "LD_LIBRARY_PATH",
            "QT_PLUGIN_PATH",
            "GSETTINGS_SCHEMA_DIR",
            "GIO_MODULE_DIR",
            "GI_TYPELIB_PATH",
            "GDK_PIXBUF_MODULE_FILE",
            "GDK_BACKEND",
        ];
        let Some(mount) = std::env::var_os("APPDIR") else {
            return;
        };
        for (name, _) in std::env::vars_os() {
            let said = name.to_string_lossy();
            if OWN.contains(&&*said) || said.starts_with("GTK_") || said.starts_with("GST_") {
                command.env_remove(&name);
            }
        }
        let lists =
            [("PATH", path.map(Into::into).or_else(|| std::env::var_os("PATH"))), ("XDG_DATA_DIRS", std::env::var_os("XDG_DATA_DIRS"))];
        for (name, list) in lists {
            let Some(list) = list else { continue };
            let others = std::env::split_paths(&list).filter(|p| !p.starts_with(&mount));
            if let Ok(others) = std::env::join_paths(others) {
                command.env(name, others);
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use std::time::Instant;

        use super::*;

        fn said(line: &str, patience: u64) -> Option<String> {
            marked(std::process::Command::new("sh").args(["-c", line]), Duration::from_secs(patience))
        }

        #[test]
        fn the_path_does_not_wait_for_what_a_start_file_left_running() {
            let start = Instant::now();
            assert_eq!(said("sleep 20 & echo hello; echo goose-path:/bin", 10), Some("/bin".into()));
            assert!(start.elapsed() < Duration::from_secs(10));
        }

        #[test]
        fn a_shell_that_never_gets_to_the_path_is_given_up() {
            assert_eq!(said("exec sleep 20", 1), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::host::Secrets;

    struct Nothing;

    impl Secrets for Nothing {
        fn get(&self, _id: &str) -> io::Result<Option<String>> {
            Ok(None)
        }

        fn keep(&self, _id: &str, _value: &str) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_agent_hears_the_system_and_the_work_folder() {
        for host in [Host::server(Nothing), Host::desk(Nothing)] {
            let about = describe(&host, Path::new("goose-work"), false);
            assert!(about.contains("- System: "));
            assert!(about.contains("- Work folder: goose-work"));
        }
    }
}
