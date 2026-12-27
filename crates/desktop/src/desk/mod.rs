//! Everything the goose does with the desktop itself.

pub mod autostart;
pub mod calm;
pub mod cover;
pub mod dark;
pub mod front;
#[cfg(windows)]
pub mod installer;
pub mod keys;
pub mod links;
#[cfg(target_os = "linux")]
pub mod package;
pub mod pointer;
#[cfg(target_os = "macos")]
pub mod reopen;
pub mod screen;
pub mod session;
pub mod sight;
pub mod single;
pub mod tray;
pub mod update;
#[cfg(any(target_os = "linux", test))]
mod xsettings;

/// The name on the desktop, for the start with the computer and for the installer.
pub const ID: &str = "io.github.junkerderprovinz.desktop_goose_unleashed";

/// What the running system lets her do. The settings page hides what she cannot.
#[derive(serde::Serialize)]
pub struct Can {
    #[serde(rename = "windows")]
    pub moves_windows: bool,
    #[serde(rename = "fullScreen")]
    pub notices_full_screen: bool,
    #[serde(rename = "screen")]
    pub copies_screen: bool,
    /// On Wayland she can neither move the pointer nor see where it is over most windows.
    #[serde(skip)]
    pub real_pointer: bool,
}

pub fn can() -> Can {
    let mac = cfg!(target_os = "macos");
    Can { moves_windows: !mac, notices_full_screen: !mac, copies_screen: cfg!(windows), real_pointer: !is_wayland() }
}

// Under XWayland both displays are there, and a Flatpak without the socket hides the one of Wayland.
fn is_wayland() -> bool {
    cfg!(target_os = "linux")
        && (std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("XDG_SESSION_TYPE").is_some_and(|kind| kind == "wayland"))
}

type Outcome<T> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
