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

    fn all(&self) -> io::Result<Map<String, Value>> {
        let text = match std::fs::read_to_string(&self.path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            text => text?,
        };
        if text.is_empty() {
            return Ok(Map::new());
        }
        serde_json::from_str(&text).map_err(|e| io::Error::other(format!("{}: {e}", self.path.display())))
    }
}

impl Secrets for KeyFile {
    fn get(&self, id: &str) -> io::Result<Option<String>> {
        Ok(self.all()?.get(id).and_then(Value::as_str).map(Into::into))
    }

    fn keep(&self, id: &str, value: &str) -> io::Result<()> {
        let _alone = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = self.all()?;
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
        // Written beside it first, a full disk costs no key.
        let new = self.path.with_extension("json.new");
        let mut file = options.open(&new)?;
        file.write_all(Value::Object(all).to_string().as_bytes())?;
        file.sync_all()?;
        std::fs::rename(&new, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_makes_no_sense_is_left_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let keys = KeyFile::new(folder.path().into());
        assert_eq!(keys.get("1").unwrap(), None);
        std::fs::write(&keys.path, r#"{"1":"a""#).unwrap();
        assert!(keys.get("1").is_err() && keys.keep("2", "b").is_err());
        assert_eq!(std::fs::read_to_string(&keys.path).unwrap(), r#"{"1":"a""#);
    }

    #[test]
    fn an_empty_file_takes_keys_again() {
        let folder = tempfile::tempdir().unwrap();
        let keys = KeyFile::new(folder.path().into());
        std::fs::write(&keys.path, "").unwrap();
        keys.keep("1", "a").unwrap();
        assert_eq!(keys.get("1").unwrap().as_deref(), Some("a"));
    }

    #[test]
    fn a_write_that_fails_costs_no_key() {
        let folder = tempfile::tempdir().unwrap();
        let keys = KeyFile::new(folder.path().into());
        keys.keep("1", "a").unwrap();
        // Nothing can be written where a folder is in the way.
        std::fs::create_dir(folder.path().join("goose-keys.json.new")).unwrap();
        assert!(keys.keep("2", "b").is_err());
        assert_eq!(keys.get("1").unwrap().as_deref(), Some("a"));
    }
}
