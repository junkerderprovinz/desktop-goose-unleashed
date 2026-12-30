//! What an AppImage and a Flatpak do differently.

use std::path::Path;
use std::process::Command;
use std::{env, io};

use tauri::utils::platform::current_exe;

use crate::desk::ID;

pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// The command that starts this program from outside. An AppImage runs from a mount that is gone
/// after its end, so its own file is started.
pub fn program() -> io::Result<Vec<String>> {
    if sandboxed() {
        return Ok(["flatpak", "run", ID].map(String::from).into());
    }
    // This one was read at the start. Once a package has replaced the running program, the system calls it deleted.
    let program = env::var_os("APPIMAGE").map_or_else(current_exe, |image| Ok(image.into()))?;
    Ok(vec![program.display().to_string()])
}

/// An AppImage points its own process at the libraries it brings along, and with those most
/// programs of the system would not run.
pub fn leave_appimage(cmd: &mut Command) {
    const OWN: &[&str] = &[
        "PYTHONHOME",
        "PYTHONPATH",
        "PYTHONDONTWRITEBYTECODE",
        "PERLLIB",
        "LD_LIBRARY_PATH",
        "QT_PLUGIN_PATH",
        "GSETTINGS_SCHEMA_DIR",
        "GIO_MODULE_DIR",
        "GI_TYPELIB_PATH",
        "GDK_PIXBUF_MODULE_FILE",
        "GDK_BACKEND",
    ];
    let Some(mount) = env::var_os("APPDIR") else { return };
    for (name, _) in env::vars_os() {
        let said = name.to_string_lossy();
        if OWN.contains(&&*said) || said.starts_with("GTK_") || said.starts_with("GST_") {
            cmd.env_remove(&name);
        }
    }
    for list in ["PATH", "XDG_DATA_DIRS"] {
        let Some(paths) = env::var_os(list) else { continue };
        let others = env::split_paths(&paths).filter(|p| !p.starts_with(&mount));
        if let Ok(others) = env::join_paths(others) {
            cmd.env(list, others);
        }
    }
}
