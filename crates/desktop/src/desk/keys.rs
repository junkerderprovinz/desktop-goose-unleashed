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
    let locked = match &e {
        // This is how a service without a default collection answers, which has nothing to unlock.
        #[cfg(target_os = "linux")]
        Error::NoStorageAccess(why) if matches!(why.downcast_ref(), Some(dbus_secret_service::Error::NoResult)) => false,
        Error::NoStorageAccess(_) => true,
        _ => false,
    };
    io::Error::new(if locked { io::ErrorKind::PermissionDenied } else { io::ErrorKind::Other }, e)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use dbus_secret_service::Error as Service;

    use super::*;

    #[test]
    fn only_a_key_ring_somebody_can_unlock_counts_as_locked() {
        let kind = |why: Service| failure(Error::NoStorageAccess(Box::new(why))).kind();
        assert_eq!(kind(Service::Locked), io::ErrorKind::PermissionDenied);
        assert_eq!(kind(Service::Prompt), io::ErrorKind::PermissionDenied);
        assert_eq!(kind(Service::NoResult), io::ErrorKind::Other);
    }
}
