use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde_json::{Map, Value};

use crate::host::Secrets;

/// The keys of the connections, in a file only this user can read.
pub struct KeyFile {
    path: PathBuf,
    writing: Mutex<()>,
}

impl KeyFile {
    pub fn new(folder: PathBuf) -> Self {
        KeyFile { path: folder.join("goose-keys.json"), writing: Mutex::new(()) }
    }

    fn all(&self) -> Map<String, Value> {
        let text = std::fs::read_to_string(&self.path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }
}

impl Secrets for KeyFile {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        Ok(self.all().get(id).and_then(Value::as_str).map(Into::into))
    }

    fn keep(&self, id: &str, value: &str) -> io::Result<()> {
        let _alone = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.all();
        if value.is_empty() {
            all.remove(id);
        } else {
            all.insert(id.into(), value.into());
        }
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.open(&self.path)?;
        file.write_all(Value::Object(all).to_string().as_bytes())
    }
}
