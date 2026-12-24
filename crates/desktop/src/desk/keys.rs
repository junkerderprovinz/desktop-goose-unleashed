//! The key ring of the system, where the keys of the connections lie.

use keyring::{Entry, Error};

use super::{Outcome, text};

const SERVICE: &str = "Desktop Goose Unleashed";

pub fn get(id: &str) -> Outcome<Option<String>> {
    match Entry::new(SERVICE, id).map_err(text)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(text(e)),
    }
}

/// An empty value forgets the key.
pub fn keep(id: &str, value: &str) -> Outcome<()> {
    let entry = Entry::new(SERVICE, id).map_err(text)?;
    if !value.is_empty() {
        return entry.set_password(value).map_err(text);
    }
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(text(e)),
    }
}
