//! Tells the desktop the user looks at from one that works behind it.

#[cfg(any(windows, test))]
struct Session {
    id: u32,
    user: String,
    active: bool,
}

/// Whether the same user already sits at an older desktop, as beside the one KnightSight opens for a helper.
#[cfg(any(windows, test))]
fn is_behind(mine: u32, all: &[Session]) -> bool {
    let Some(me) = all.iter().find(|s| s.id == mine) else { return false };
    all.iter().any(|s| s.active && s.id < mine && s.user == me.user)
}

#[cfg(not(windows))]
pub fn is_hidden() -> bool {
    false
}

#[cfg(windows)]
pub fn is_hidden() -> bool {
    windows::mine().is_some_and(|mine| is_behind(mine, &windows::all()))
}

#[cfg(windows)]
mod windows {
    use std::ptr;
    use std::slice;

    use windows_sys::Win32::System::RemoteDesktop::{
        ProcessIdToSessionId, WTS_CURRENT_SERVER_HANDLE, WTS_SESSION_INFOW, WTSActive, WTSEnumerateSessionsW, WTSFreeMemory,
        WTSQuerySessionInformationW, WTSUserName,
    };

    use super::Session;

    pub fn mine() -> Option<u32> {
        let mut id = 0;
        (unsafe { ProcessIdToSessionId(std::process::id(), &raw mut id) } != 0).then_some(id)
    }

    pub fn all() -> Vec<Session> {
        let mut list: *mut WTS_SESSION_INFOW = ptr::null_mut();
        let mut count = 0;
        if unsafe { WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &raw mut list, &raw mut count) } == 0 {
            return Vec::new();
        }
        let sessions = unsafe { slice::from_raw_parts(list, count as usize) }
            .iter()
            .map(|s| Session { id: s.SessionId, user: user(s.SessionId), active: s.State == WTSActive })
            .collect();
        unsafe { WTSFreeMemory(list.cast()) };
        sessions
    }

    fn user(session: u32) -> String {
        let mut name = ptr::null_mut();
        let mut bytes = 0;
        if unsafe { WTSQuerySessionInformationW(WTS_CURRENT_SERVER_HANDLE, session, WTSUserName, &raw mut name, &raw mut bytes) } == 0 {
            return String::new();
        }
        let units = unsafe { slice::from_raw_parts(name, bytes as usize / 2) };
        let user = String::from_utf16_lossy(units).trim_end_matches('\0').to_owned();
        unsafe { WTSFreeMemory(name.cast()) };
        user
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(id: u32, user: &str, active: bool) -> Session {
        Session { id, user: user.into(), active }
    }

    #[test]
    fn a_second_desktop_of_the_same_user_works_behind_the_first() {
        let all = [session(0, "", false), session(1, "Honk", true), session(2, "Honk", true)];
        assert!(is_behind(2, &all));
        assert!(!is_behind(1, &all));
    }

    #[test]
    fn a_desktop_whose_window_is_closed_still_works_behind_the_first() {
        assert!(is_behind(2, &[session(1, "Honk", true), session(2, "Honk", false)]));
    }

    #[test]
    fn a_desktop_from_afar_is_the_one_in_use() {
        assert!(!is_behind(3, &[session(1, "", true), session(3, "Honk", true)]));
        assert!(!is_behind(3, &[session(2, "Honk", false), session(3, "Honk", true)]));
    }

    #[cfg(windows)]
    #[test]
    fn windows_names_the_session_of_this_process() {
        let mine = windows::mine().unwrap();
        assert!(windows::all().iter().any(|s| s.id == mine));
    }

    #[test]
    fn two_users_each_have_their_own() {
        assert!(!is_behind(2, &[session(1, "Booh", true), session(2, "Honk", true)]));
    }
}
