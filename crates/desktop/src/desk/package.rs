//! What an AppImage and a Flatpak do differently.

use std::path::Path;
use std::process::Command;

pub fn sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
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
    let Some(mount) = std::env::var_os("APPDIR") else { return };
    for (name, _) in std::env::vars_os() {
        let said = name.to_string_lossy();
        if OWN.contains(&&*said) || said.starts_with("GTK_") || said.starts_with("GST_") {
            cmd.env_remove(&name);
        }
    }
    for list in ["PATH", "XDG_DATA_DIRS"] {
        let Some(paths) = std::env::var_os(list) else { continue };
        let others = std::env::split_paths(&paths).filter(|p| !p.starts_with(&mount));
        if let Ok(others) = std::env::join_paths(others) {
            cmd.env(list, others);
        }
    }
}
