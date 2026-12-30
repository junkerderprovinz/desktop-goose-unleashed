//! Finds a newer release on GitHub and puts it where the next start picks it up.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Can, Outcome, text};

// The installer uses this name for the entry under Apps, the update task and the folder in ProgramData.
#[cfg(windows)]
const PRODUCT: &str = "Desktop Goose Unleashed";
#[cfg(windows)]
const REFUSED: &str = "Windows did not get permission to update";
const RELEASES: &str = "https://api.github.com/repos/junkerderprovinz/desktop-goose-unleashed/releases/latest";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Serialize, Clone, Default, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Stand {
    #[default]
    Unchecked,
    Checking,
    #[serde(rename_all = "camelCase")]
    Current {
        checked_at: u64,
    },
    Available {
        version: String,
    },
    Downloading {
        percent: u64,
    },
    Ready {
        version: String,
    },
    Failed {
        reason: String,
    },
}

/// What the settings page asks about the program.
#[derive(Serialize)]
pub struct About {
    /// Whether this copy can replace itself.
    able: bool,
    auto: bool,
    stand: Stand,
    can: Can,
    wayland: bool,
}

struct Release {
    version: String,
    file: String,
    sums: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).user_agent("desktop-goose-unleashed").build().into()
}

fn arch() -> &'static str {
    if cfg!(target_arch = "aarch64") { "arm64" } else { "amd64" }
}

/// The .app around a program on a Mac.
fn bundle(exe: &Path) -> Option<&Path> {
    exe.ancestors().nth(3).filter(|p| p.extension().is_some_and(|e| e == "app"))
}

/// The file on a release that replaces this copy, and the file or .app it replaces.
fn target() -> Option<(String, PathBuf)> {
    let exe = std::env::current_exe().ok()?;
    let (name, path) = if cfg!(windows) {
        (format!("windows-{}-portable.exe", arch()), exe)
    } else if cfg!(target_os = "macos") {
        ("macos-universal.zip".into(), bundle(&exe)?.into())
    } else {
        // The AppImage runs from a read-only mount of the file it names here.
        (format!("linux-{}.AppImage", arch()), std::env::var_os("APPIMAGE")?.into())
    };
    Some((format!("desktop-goose-unleashed-{name}"), path))
}

/// The newest release, unless it is no newer than the version given.
fn newest(releases: &str, than: &Version, asset: &str) -> Outcome<Option<Release>> {
    let mut reply = match agent().get(releases).header("Accept", "application/vnd.github+json").call() {
        // Before the first release there is nothing to find.
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        reply => reply.map_err(text)?,
    };
    let release: serde_json::Value = serde_json::from_str(&reply.body_mut().read_to_string().map_err(text)?).map_err(text)?;
    let tag = release["tag_name"].as_str().unwrap_or_default().trim_start_matches('v');
    let found = Version::parse(tag).map_err(text)?;
    if !found.pre.is_empty() || found <= *than {
        return Ok(None);
    }
    let link = |name: &str| {
        let asset = release["assets"].as_array()?.iter().find(|a| a["name"] == name)?;
        asset["browser_download_url"].as_str().map(String::from)
    };
    let missing = |name: &str| format!("release {tag} has no {name}");
    Ok(Some(Release {
        version: tag.into(),
        file: link(asset).ok_or_else(|| missing(asset))?,
        sums: link("checksums.txt").ok_or_else(|| missing("checksums.txt"))?,
    }))
}

/// Downloads the release next to what it replaces, so a rename can put it in place, and checks its sum.
fn fetch(release: &Release, asset: &str, to: &Path, progress: impl Fn(u64)) -> Outcome<()> {
    let mut file = File::create(to).map_err(text)?;
    let sums = agent().get(&release.sums).call().and_then(|mut r| r.body_mut().read_to_string()).map_err(text)?;
    let want = sums
        .lines()
        .filter_map(|l| l.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim_start_matches([' ', '*']) == asset)
        .map(|(sum, _)| sum)
        .ok_or_else(|| format!("checksums.txt does not name {asset}"))?;
    let reply = agent().get(&release.file).call().map_err(text)?;
    let size = reply.body().content_length().unwrap_or(0);
    let mut body = reply.into_body().into_reader();
    let mut hash = Sha256::new();
    let mut chunk = vec![0; 1 << 16];
    let (mut done, mut shown) = (0, 0);
    loop {
        let n = body.read(&mut chunk).map_err(text)?;
        if n == 0 {
            break;
        }
        file.write_all(&chunk[..n]).map_err(text)?;
        hash.update(&chunk[..n]);
        done += n as u64;
        let percent = (done * 100).checked_div(size).unwrap_or(0);
        if percent > shown {
            shown = percent;
            progress(percent);
        }
    }
    // It replaces the program under a new name, which can reach the disk before the file does.
    file.sync_all().map_err(text)?;
    let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if got.eq_ignore_ascii_case(want) { Ok(()) } else { Err(format!("{asset} does not match its checksum")) }
}

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(end);
    name.into()
}

/// A name for a file in use when .old is taken. PommelPorter gives the same ones.
fn hidden(path: &Path, end: &str) -> PathBuf {
    path.with_file_name(format!(".{}.update-{end}", path.file_name().unwrap_or_default().display()))
}

fn remove(path: &Path) {
    let _ = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}

/// Windows and macOS keep what is running, so it steps aside as .old until the next start removes it.
fn swap(path: &Path, fresh: &Path) -> io::Result<()> {
    if cfg!(target_os = "linux") {
        fs::set_permissions(fresh, fs::metadata(path)?.permissions())?;
        return fs::rename(fresh, path);
    }
    let old = beside(path, ".old");
    remove(&old);
    // An .old that will not go is what runs, and the update task runs from the file at path.
    let aside = if old.exists() { hidden(path, &std::process::id().to_string()) } else { old };
    rename(path, &aside)?;
    rename(fresh, path).inspect_err(|_| drop(fs::rename(&aside, path)))
}

/// Where a program is after [`swap`] has put another in its place.
pub fn stepped_aside(exe: &Path) -> PathBuf {
    match bundle(exe) {
        Some(app) => beside(app, ".old").join(exe.strip_prefix(app).unwrap()),
        None => beside(exe, ".old"),
    }
}

/// A virus scanner holds a program it has just seen written, and until it lets go nobody can move it.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..30 {
        match fs::rename(from, to) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
    fs::rename(from, to)
}

#[cfg(target_os = "macos")]
fn unpack(archive: &Path, to: &Path) -> Outcome<PathBuf> {
    remove(to);
    let done = std::process::Command::new("ditto").args(["-x", "-k"]).arg(archive).arg(to).status().map_err(text)?;
    let app = fs::read_dir(to).map_err(text)?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "app"));
    app.filter(|_| done.success()).ok_or_else(|| "there is no app in the download".into())
}

/// Puts the newest release in place and returns its version, or nothing when there is none newer.
fn install(running: &Version, progress: impl Fn(u64)) -> Outcome<Option<String>> {
    let (asset, path) = target().ok_or("this copy cannot replace itself")?;
    let Some(release) = newest(RELEASES, running, &asset)? else { return Ok(None) };
    let download = beside(&path, ".new");
    let done = fetch(&release, &asset, &download, progress).and_then(|_| {
        #[cfg(target_os = "macos")]
        {
            let folder = beside(&path, ".unpacked");
            let done = unpack(&download, &folder).and_then(|app| swap(&path, &app).map_err(text));
            remove(&folder);
            done
        }
        #[cfg(not(target_os = "macos"))]
        swap(&path, &download).map_err(text)
    });
    remove(&download);
    done.map(|_| Some(release.version))
}

/// Whether a new version comes by itself. The installer on Windows writes the same file.
#[derive(Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Choice {
    auto_update: Option<bool>,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

fn choice(file: &Path) -> Choice {
    fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn is_auto(file: &Path) -> bool {
    choice(file).auto_update.unwrap_or(true)
}

/// The copy the installer put in place for everybody. Only its update task, which starts the
/// program with --update, or an administrator may replace it.
#[cfg(windows)]
pub mod installed {
    use std::path::PathBuf;

    use windows_registry::LOCAL_MACHINE;

    use super::*;

    fn entry() -> String {
        format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{PRODUCT}")
    }

    pub fn is_this() -> bool {
        let folder = LOCAL_MACHINE.open(entry()).and_then(|k| k.get_string("InstallLocation"));
        let exe = std::env::current_exe().ok();
        let own = exe.as_deref().and_then(Path::parent).map(|p| p.display().to_string());
        folder.is_ok_and(|f| own.is_some_and(|own| f.trim_end_matches('\\').eq_ignore_ascii_case(&own)))
    }

    /// The version in place, which is newer than the running one after an update.
    pub fn version() -> Option<String> {
        LOCAL_MACHINE.open(entry()).and_then(|k| k.get_string("DisplayVersion")).ok()
    }

    pub fn data() -> PathBuf {
        PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join(PRODUCT)
    }

    /// What the update task runs, and with asked what "Update now" runs as an administrator.
    pub fn update(running: &Version, asked: bool) -> Outcome<()> {
        if !is_this() {
            return Err("this is not the installed copy".into());
        }
        clean();
        if !asked && !is_auto(&data().join("settings.json")) {
            return Ok(());
        }
        let done = install(running, |_| {}).map(|version| version.unwrap_or_else(|| running.to_string())).map(|version| {
            // Where the task runs as the user, the entry is closed to it and follows with the next installer.
            let entry = LOCAL_MACHINE.options().read().write().open(entry());
            let _ = entry.and_then(|k| k.set_string("DisplayVersion", &version));
            format!("{version} is in place")
        });
        let line = done.as_ref().unwrap_or_else(|e| e);
        let _ = fs::write(data().join("update.log"), format!("{line}\r\n"));
        done.map(drop)
    }

    fn written(log: &Path) -> Option<SystemTime> {
        fs::metadata(log).and_then(|about| about.modified()).ok()
    }

    /// Why nothing was updated. A log as old as `before` tells of another run.
    fn reason(log: &Path, before: Option<SystemTime>) -> String {
        let said = fs::read_to_string(log).ok().filter(|_| written(log) != before);
        said.map_or(REFUSED.into(), |said| said.trim().into())
    }

    /// Windows asks for an administrator, and this waits until the update is through.
    pub fn update_as_admin() -> Outcome<()> {
        use std::os::windows::process::CommandExt;
        let log = data().join("update.log");
        let before = written(&log);
        let exe = std::env::current_exe().map_err(text)?.display().to_string().replace('\'', "''");
        let line = format!("exit (Start-Process '{exe}' -ArgumentList '--update','now' -Verb RunAs -Wait -PassThru).ExitCode");
        let mut shell = std::process::Command::new("powershell");
        shell.args(["-NoProfile", "-NonInteractive", "-Command", &line]).creation_flags(0x0800_0000);
        if shell.status().map_err(text)?.success() { Ok(()) } else { Err(reason(&log, before)) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_log_of_another_run_is_no_reason() {
            let log = std::env::temp_dir().join(format!("goose-update-{}.log", std::process::id()));
            assert_eq!(reason(&log, None), REFUSED);
            fs::write(&log, "1.0.5 is in place\r\n").unwrap();
            assert_eq!(reason(&log, written(&log)), REFUSED);
            assert_eq!(reason(&log, None), "1.0.5 is in place");
            fs::remove_file(log).unwrap();
        }
    }
}

/// Removes what the updates before left behind.
fn clean() {
    if let Some((_, path)) = target() {
        sweep(&path);
    }
}

/// Windows can hold a program for a moment after it has ended, so what will not go is tried again.
fn sweep(path: &Path) {
    let mut files = leftovers(path);
    for _ in 0..30 {
        files.retain(|file| {
            remove(file);
            file.exists()
        });
        if files.is_empty() {
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn leftovers(path: &Path) -> Vec<PathBuf> {
    let start = hidden(path, "").display().to_string();
    let beside_it = path.parent().and_then(|folder| fs::read_dir(folder).ok()).into_iter().flatten().flatten().map(|e| e.path());
    let hidden = beside_it.filter(|file| file.display().to_string().starts_with(&start));
    [".old", ".new", ".unpacked"].map(|end| beside(path, end)).into_iter().chain(hidden).collect()
}

fn current() -> Stand {
    Stand::Current { checked_at: SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }
}

fn failed(reason: String) -> Stand {
    Stand::Failed { reason }
}

type Ear = Box<dyn Fn(&Stand) + Send + Sync>;

/// Looks for new versions and tells how far that has come.
pub struct Updates {
    running: Version,
    file: PathBuf,
    stand: Mutex<Stand>,
    ear: Ear,
}

impl Updates {
    /// The choice of a copy that updates itself is kept in `folder`.
    pub fn new(running: Version, folder: &Path, ear: Ear) -> Arc<Self> {
        let file = folder.join("update.json");
        #[cfg(windows)]
        let file = if installed::is_this() { installed::data().join("settings.json") } else { file };
        Arc::new(Self { running, file, stand: Mutex::default(), ear })
    }

    fn tell(&self, stand: Stand) {
        *self.stand.lock().unwrap() = stand.clone();
        (self.ear)(&stand);
    }

    fn is_busy(&self) -> bool {
        matches!(*self.stand.lock().unwrap(), Stand::Checking | Stand::Downloading { .. } | Stand::Ready { .. })
    }

    /// The version an update task has put in place while this one runs.
    fn in_place(&self) -> Option<Stand> {
        #[cfg(windows)]
        if installed::is_this() {
            let version = installed::version().filter(|v| Version::parse(v).is_ok_and(|v| v > self.running))?;
            return Some(Stand::Ready { version });
        }
        None
    }

    pub fn about(&self) -> About {
        let can = super::can();
        About {
            able: target().is_some(),
            auto: is_auto(&self.file),
            stand: self.stand.lock().unwrap().clone(),
            wayland: !can.real_pointer,
            can,
        }
    }

    pub fn check(&self) {
        if self.is_busy() {
            return;
        }
        self.tell(Stand::Checking);
        let asset = target().map_or("checksums.txt".into(), |(asset, _)| asset);
        let found = newest(RELEASES, &self.running, &asset);
        self.tell(self.in_place().unwrap_or_else(|| match found {
            Ok(Some(release)) => Stand::Available { version: release.version },
            Ok(None) => current(),
            Err(e) => failed(e),
        }));
    }

    pub fn install(&self) {
        if self.is_busy() {
            return;
        }
        self.tell(Stand::Downloading { percent: 0 });
        #[cfg(windows)]
        if installed::is_this() {
            let done = installed::update_as_admin();
            return self.tell(done.map_or_else(failed, |()| self.in_place().unwrap_or_else(current)));
        }
        let done = install(&self.running, |percent| self.tell(Stand::Downloading { percent }));
        self.tell(match done {
            Ok(Some(version)) => Stand::Ready { version },
            Ok(None) => current(),
            Err(e) => failed(e),
        });
    }

    pub fn set_auto(&self, on: bool) -> Outcome<()> {
        let wanted = Choice { auto_update: Some(on), ..choice(&self.file) };
        fs::create_dir_all(self.file.parent().unwrap()).map_err(text)?;
        // The installer lets everybody change this one file and nothing beside it.
        fs::write(&self.file, serde_json::to_vec(&wanted).unwrap()).map_err(text)
    }

    /// Whether a new version comes without anybody asking for it.
    pub fn is_automatic(&self) -> bool {
        target().is_some() && is_auto(&self.file)
    }

    /// Looks once a day while the program runs.
    pub fn watch(self: Arc<Self>) {
        if cfg!(debug_assertions) {
            return;
        }
        thread::spawn(move || {
            clean();
            thread::sleep(Duration::from_secs(60));
            let mut next = Instant::now();
            loop {
                if let Some(ready) = self.in_place().filter(|_| !self.is_busy()) {
                    self.tell(ready);
                }
                if Instant::now() >= next {
                    next = Instant::now() + DAY;
                    self.look();
                }
                thread::sleep(Duration::from_secs(600));
            }
        });
    }

    fn look(&self) {
        if !self.is_automatic() {
            return self.check();
        }
        // The installed copy has a task for that.
        #[cfg(windows)]
        if installed::is_this() {
            return;
        }
        self.install();
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    use super::*;

    const ASSET: &str = "goose.bin";

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    /// A stand-in for GitHub with one release.
    fn github(tag: &'static str, sums: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let home = format!("http://{}", listener.local_addr().unwrap());
        let base = home.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut lines = BufReader::new(&stream).lines().map_while(Result::ok).take_while(|l| !l.is_empty());
                let asked = lines.next().unwrap_or_default();
                lines.for_each(drop);
                let link = |name: &str| format!(r#"{{"name":"{name}","browser_download_url":"{base}/{name}"}}"#);
                let body = match asked.split(' ').nth(1) {
                    Some("/latest") => format!(r#"{{"tag_name":"{tag}","assets":[{},{}]}}"#, link(ASSET), link("checksums.txt")),
                    Some("/checksums.txt") => sums.into(),
                    _ => "honk".into(),
                };
                let _ = write!(&stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        home
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("goose-update-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_a_newer_finished_release_counts() {
        let found = |tag, running| newest(&format!("{}/latest", github(tag, "")), &version(running), ASSET).unwrap().map(|r| r.version);
        assert_eq!(found("v1.10.0", "1.9.3"), Some("1.10.0".into()));
        assert_eq!(found("v1.9.3", "1.9.3"), None);
        assert_eq!(found("v1.9.2", "1.9.3"), None);
        assert_eq!(found("v2.0.0-rc1", "1.9.3"), None);
        let bare = newest(&format!("{}/latest", github("v2.0.0", "")), &version("1.0.0"), "other.bin");
        assert!(bare.is_err_and(|e| e.contains("other.bin")));
    }

    #[test]
    fn a_download_has_to_match_its_checksum() {
        let dir = folder("sums");
        let fetched = |sums| {
            let release = newest(&format!("{}/latest", github("v2.0.0", sums)), &version("1.0.0"), ASSET).unwrap().unwrap();
            fetch(&release, ASSET, &dir.join("new"), |_| {})
        };
        assert_eq!(
            fetched("4b14a1c8dec14cd3aa8a40a8d4f16c62a8a7b9d2d85a7b05e4a3b0a6c8ed0000  goose.bin\n").unwrap_err(),
            "goose.bin does not match its checksum"
        );
        assert_eq!(fetched("abc  other.bin\n").unwrap_err(), "checksums.txt does not name goose.bin");
        fetched(HONK).unwrap();
        assert_eq!(fs::read_to_string(dir.join("new")).unwrap(), "honk");
        fs::remove_dir_all(dir).unwrap();
    }

    const HONK: &str = "4de18cc93efe15c1d1cc2407cfc9f054b4d9217975538ac005dba541acee1954  other.bin\n4de18cc93efe15c1d1cc2407cfc9f054b4d9217975538ac005dba541acee1954 *goose.bin\n";

    #[test]
    fn the_new_version_takes_the_place_of_the_old() {
        let dir = folder("swap");
        let (path, fresh) = (dir.join("goose"), dir.join("goose.new"));
        for round in ["second", "third"] {
            fs::write(&path, "first").unwrap();
            fs::write(&fresh, round).unwrap();
            swap(&path, &fresh).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), round);
            assert!(!fresh.exists());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_version_comes_while_the_two_before_it_run() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};

        let dir = folder("third");
        let [path, old, fresh] = ["goose.exe", "goose.exe.old", "goose.exe.new"].map(|name| dir.join(name));
        // It waits for a line that never comes.
        let shell = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
        let running = [&old, &path].map(|copy| {
            fs::copy(&shell, copy).unwrap();
            Command::new(copy)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x0800_0000)
                .spawn()
                .unwrap()
        });
        fs::write(&fresh, "third").unwrap();
        let done = swap(&path, &fresh);
        for mut shell in running {
            shell.kill().unwrap();
            shell.wait().unwrap();
        }
        done.unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "third");
        assert!(old.exists());
        sweep(&path);
        let left: Vec<_> = fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(left, [path]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_page_learns_what_the_desktop_lets_her_do() {
        let file = folder("about").join("update.json");
        let about = Updates::new(version("1.0.0"), file.parent().unwrap(), Box::new(|_| {})).about();
        let about = serde_json::to_value(about).unwrap();
        let (mac, windows) = (cfg!(target_os = "macos"), cfg!(windows));
        assert_eq!(about["can"], serde_json::json!({ "windows": !mac, "fullScreen": !mac, "screen": windows }));
        assert!(about["wayland"].is_boolean());
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn the_switch_keeps_what_else_the_installer_wrote() {
        let file = folder("choice").join("settings.json");
        assert!(is_auto(&file));
        fs::write(&file, r#"{"autoUpdate":false,"language":"de"}"#).unwrap();
        assert!(!is_auto(&file));
        let again = serde_json::to_string(&Choice { auto_update: Some(true), ..choice(&file) }).unwrap();
        assert_eq!(again, r#"{"autoUpdate":true,"language":"de"}"#);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
