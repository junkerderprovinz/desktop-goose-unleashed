use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use goose_core::{Helper, Settings};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

pub const IDENTIFIER: &str = "com.junkerderprovinz.desktopgooseunleashed";

const SETTINGS: &str = "settings.json";
const MEMORY: &str = "memory.json";
const HISTORY: &str = "history.json";
/// The history of the panel goes back at least this many exchanges, and further where they would tear a talk apart.
const REMEMBERED: usize = 200;

/// Where a web view keeps what its pages store. The uninstaller on Windows clears this folder when asked to.
pub fn web_folder() -> Option<PathBuf> {
    Some(if cfg!(windows) {
        dirs::data_dir()?.join("desktop-goose-unleashed.exe")
    } else if cfg!(target_os = "macos") {
        dirs::home_dir()?.join("Library/WebKit").join(IDENTIFIER)
    } else {
        dirs::data_dir()?.join(IDENTIFIER)
    })
}

pub fn config_folder() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(IDENTIFIER))
}

/// Where the files of the [`Store`] lie, which on Windows has to be a place the uninstaller knows.
pub fn home() -> Option<PathBuf> {
    if cfg!(windows) { web_folder() } else { config_folder() }
}

/// Whether version 1.0 left something in the web view.
pub fn has_past() -> bool {
    web_folder().is_some_and(|folder| if cfg!(windows) { folder.join("EBWebView").exists() } else { folder.exists() })
}

/// Everything she keeps between two starts, as files in a folder.
pub struct Store {
    folder: PathBuf,
    settings: Map<String, Value>,
    memory: HashMap<String, String>,
}

impl Store {
    pub fn open(folder: PathBuf) -> Self {
        Self { settings: read(&folder, SETTINGS), memory: read(&folder, MEMORY), folder }
    }

    /// The rest can be there before anybody has met her, because the installer lets her start with the computer.
    pub fn is_new(&self) -> bool {
        self.settings.get("helper").is_none_or(Value::is_null)
    }

    /// The settings as she reads them.
    pub fn settings(&self) -> Settings {
        // One field without a value would throw out all the others.
        let is_whole = |value: &Value| !value.is_null() && !value.as_array().is_some_and(|parts| parts.contains(&Value::Null));
        let whole = self.settings.iter().filter(|(_, value)| is_whole(value)).map(|(key, value)| (key.clone(), value.clone()));
        serde_json::from_value(Value::Object(whole.collect())).unwrap_or_default()
    }

    /// The settings as the windows wrote them.
    pub fn saved(&self) -> Value {
        Value::Object(self.settings.clone())
    }

    pub fn change(&mut self, patch: Map<String, Value>) -> io::Result<()> {
        self.settings.extend(patch);
        self.write(SETTINGS, &serde_json::to_vec_pretty(&self.settings)?)
    }

    pub fn memory(&self) -> &HashMap<String, String> {
        &self.memory
    }

    pub fn keep(&mut self, key: &str, value: String) -> io::Result<()> {
        self.memory.insert(key.into(), value);
        self.write(MEMORY, &serde_json::to_vec(&self.memory)?)
    }

    /// What was said in the panel, the latest last.
    pub fn history(&self) -> Vec<Value> {
        read(&self.folder, HISTORY)
    }

    pub fn remember(&self, exchange: Value) -> io::Result<()> {
        let mut history = self.history();
        history.push(exchange);
        shorten(&mut history);
        self.write(HISTORY, &serde_json::to_vec(&history)?)
    }

    pub fn forget(&self) -> io::Result<()> {
        self.write(HISTORY, b"[]")
    }

    pub fn honks(&self) -> Vec<Vec<u8>> {
        pile(&self.folder.join("honks"))
    }

    pub fn set_honks(&self, sounds: &[Vec<u8>]) -> io::Result<()> {
        replace(&self.folder.join("honks"), sounds)
    }

    /// The pictures the user brought along for a helper.
    pub fn memes(&self, helper: Helper) -> Vec<Vec<u8>> {
        pile(&self.folder.join("memes").join(helper.id()))
    }

    pub fn set_memes(&self, helper: Helper, pictures: &[Vec<u8>]) -> io::Result<()> {
        replace(&self.folder.join("memes").join(helper.id()), pictures)
    }

    // A computer that goes down while a file is written leaves half of it, so the old one stays until the new one is whole.
    fn write(&self, file: &str, text: &[u8]) -> io::Result<()> {
        fs::create_dir_all(&self.folder)?;
        let fresh = self.folder.join(format!("{file}.new"));
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut out = options.open(&fresh)?;
        out.write_all(text)?;
        // The new name can reach the disk before the text does. Her steps go into the memory every few seconds, and
        // waiting for the disk that often would make her stumble.
        if file != MEMORY {
            out.sync_all()?;
        }
        drop(out);
        fs::rename(fresh, self.folder.join(file))
    }
}

/// Lets go of the talks that rested longest. One that fills the history alone loses its beginning.
fn shorten(history: &mut Vec<Value>) {
    // Older versions gave a talk no number, and there every task is one.
    let number = |exchange: &Value| exchange["talk"].as_f64().or(exchange["at"].as_f64());
    while history.len() > REMEMBERED {
        let goes_on = |i: usize| history[i + 1..].iter().any(|later| number(later) == number(&history[i]));
        let oldest = (0..history.len()).find(|i| !goes_on(*i)).and_then(|i| number(&history[i]));
        match history.iter().filter(|exchange| number(exchange) != oldest).count() {
            0 => drop(history.remove(0)),
            REMEMBERED.. => history.retain(|exchange| number(exchange) != oldest),
            _ => return,
        }
    }
}

/// What a file holds. One that makes no sense gets another name, or the next change would write over it.
fn read<T: DeserializeOwned + Default>(folder: &Path, file: &str) -> T {
    let path = folder.join(file);
    let Ok(text) = fs::read(&path) else { return T::default() };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        eprintln!("{file} cannot be read: {e}");
        let _ = fs::rename(&path, folder.join(format!("{file}.broken")));
        T::default()
    })
}

fn pile(folder: &Path) -> Vec<Vec<u8>> {
    (0..).map_while(|i| fs::read(folder.join(i.to_string())).ok()).collect()
}

fn replace(folder: &Path, files: &[Vec<u8>]) -> io::Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder)?;
    }
    fs::create_dir_all(folder)?;
    files.iter().enumerate().try_for_each(|(i, file)| fs::write(folder.join(i.to_string()), file))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("goose-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn half_a_time_leaves_the_other_settings_alone() {
        let mut store = Store::open(folder("half"));
        let halves = json!({ "helper": "booh", "volume": 30, "digestAt": null, "nightHours": [null, "07:00"] });
        store.change(object(halves)).unwrap();
        let settings = store.settings();
        assert_eq!((settings.helper, settings.volume), (Some(goose_core::Helper::Booh), 30.));
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn a_change_outlives_the_program_and_leaves_the_rest_alone() {
        let folder = folder("change");
        let mut store = Store::open(folder.clone());
        store.change(object(json!({ "volume": 30, "theme": "dark" }))).unwrap();
        store.change(object(json!({ "volume": 40 }))).unwrap();
        store.keep("goose-told", "[1]".into()).unwrap();

        let store = Store::open(folder.clone());
        assert_eq!(store.saved(), json!({ "volume": 40, "theme": "dark" }));
        assert_eq!(store.settings().volume, 40.);
        assert_eq!(store.memory()["goose-told"], "[1]");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_history_outlives_the_program_and_lets_go_of_the_oldest() {
        let folder = folder("history");
        let store = Store::open(folder.clone());
        assert!(store.history().is_empty());
        for at in 0..=REMEMBERED {
            store.remember(json!({ "at": at })).unwrap();
        }
        let history = Store::open(folder.clone()).history();
        assert_eq!((history.len(), &history[0]["at"], &history[REMEMBERED - 1]["at"]), (REMEMBERED, &json!(1), &json!(REMEMBERED)));
        store.forget().unwrap();
        assert!(Store::open(folder.clone()).history().is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    fn ats(store: &Store) -> Vec<i64> {
        store.history().iter().map(|exchange| exchange["at"].as_f64().unwrap() as i64).collect()
    }

    #[test]
    fn the_history_lets_go_of_whole_talks_and_keeps_the_ones_that_went_on() {
        let store = Store::open(folder("talks"));
        store.remember(json!({ "at": 1. })).unwrap();
        for at in 2..=4 {
            store.remember(json!({ "at": at, "talk": 2, "from": null })).unwrap();
        }
        for at in 5..=REMEMBERED {
            store.remember(json!({ "at": at })).unwrap();
        }
        store.remember(json!({ "at": 201, "talk": 1 })).unwrap();
        assert_eq!(ats(&store).len(), REMEMBERED + 1);
        for at in 202..=203 {
            store.remember(json!({ "at": at, "talk": 1 })).unwrap();
        }
        let kept = ats(&store);
        assert_eq!((kept.len(), &kept[..3]), (REMEMBERED, &[1, 5, 6][..]));
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn a_talk_that_fills_the_history_alone_loses_its_beginning() {
        let store = Store::open(folder("endless"));
        for at in 0..=REMEMBERED {
            store.remember(json!({ "at": at, "talk": 7 })).unwrap();
        }
        assert_eq!((ats(&store).len(), ats(&store)[0]), (REMEMBERED, 1));
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn nobody_else_on_the_computer_reads_the_history() {
        use std::os::unix::fs::PermissionsExt;

        let store = Store::open(folder("private"));
        store.remember(json!({})).unwrap();
        let mode = fs::metadata(store.folder.join(HISTORY)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn she_is_new_until_somebody_picks_a_helper() {
        let folder = folder("new");
        let mut store = Store::open(folder.clone());
        assert!(store.is_new());
        store.change(object(json!({ "autostart": true, "helper": null }))).unwrap();
        assert!(store.is_new());
        store.change(object(json!({ "helper": "booh" }))).unwrap();
        assert!(!store.is_new());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_new_pile_replaces_the_old_one() {
        let store = Store::open(folder("piles"));
        let (a, b) = (b"a".to_vec(), b"b".to_vec());
        store.set_memes(Helper::Booh, &[a.clone(), b.clone()]).unwrap();
        assert_eq!(store.memes(Helper::Booh), [a, b.clone()]);
        store.set_memes(Helper::Booh, std::slice::from_ref(&b)).unwrap();
        assert_eq!(store.memes(Helper::Booh), [b]);
        assert!(store.memes(Helper::Goose).is_empty() && store.honks().is_empty());
        fs::remove_dir_all(store.folder).unwrap();
    }

    #[test]
    fn a_file_nobody_can_read_is_kept_under_another_name() {
        let folder = folder("broken");
        fs::create_dir_all(&folder).unwrap();
        let files = [SETTINGS, MEMORY, HISTORY];
        for file in files {
            fs::write(folder.join(file), format!("half of {file}")).unwrap();
        }
        let mut store = Store::open(folder.clone());
        store.change(object(json!({ "volume": 40 }))).unwrap();
        store.keep("goose-told", "[1]".into()).unwrap();
        store.remember(json!({ "at": 1 })).unwrap();
        for file in files {
            assert_eq!(fs::read_to_string(folder.join(format!("{file}.broken"))).unwrap(), format!("half of {file}"));
        }
        fs::remove_dir_all(folder).unwrap();
    }
}
