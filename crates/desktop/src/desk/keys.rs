//! The key ring of the system, where the keys of the connections lie.

use std::io;

use keyring::{Entry, Error};

const SERVICE: &str = "Desktop Goose Unleashed";

pub fn get(id: &str) -> io::Result<Option<String>> {
    match Entry::new(SERVICE, id).map_err(failure)?.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(Error::NoEntry) => Ok(None),
        Err(e) => Err(failure(e)),
    }
}

/// An empty value forgets the key.
pub fn keep(id: &str, value: &str) -> io::Result<()> {
    let entry = Entry::new(SERVICE, id).map_err(failure)?;
    if !value.is_empty() {
        return entry.set_password(value).map_err(failure);
    }
    match entry.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(e) => Err(failure(e)),
    }
}

/// Tells a key ring that somebody left locked from one that is not there.
fn failure(e: Error) -> io::Error {
    let kind = if matches!(e, Error::NoStorageAccess(_)) { io::ErrorKind::PermissionDenied } else { io::ErrorKind::Other };
    io::Error::new(kind, e)
}
