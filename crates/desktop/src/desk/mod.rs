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

type Outcome<T> = Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}
