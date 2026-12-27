//! Lets the goose come up together with the computer.

pub use system::{is_on, set};

/// Desktops switch an entry off without taking it away.
#[cfg(any(target_os = "linux", test))]
fn is_live(entry: &str) -> bool {
    !entry.lines().any(|line| matches!(line.replace(' ', "").as_str(), "Hidden=true" | "X-GNOME-Autostart-enabled=false"))
}

#[cfg(not(target_os = "linux"))]
mod system {
    use crate::desk::{Outcome, text};

    fn entry() -> Outcome<auto_launch::AutoLaunch> {
        let program = std::env::current_exe().map_err(text)?;
        auto_launch::AutoLaunchBuilder::new()
            .set_app_name("Desktop Goose Unleashed")
            .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
            .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
            .set_app_path(&program.display().to_string())
            .build()
            .map_err(text)
    }

    pub fn is_on() -> Outcome<bool> {
        entry()?.is_enabled().map_err(text)
    }

    pub fn set(on: bool) -> Outcome<()> {
        let entry = entry()?;
        if on { entry.enable() } else { entry.disable() }.map_err(text)
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;
    use std::{env, fs, io};

    use super::is_live;
    use crate::desk::{ID, Outcome, package, text};

    // A Flatpak sees a folder of its own as the place for settings, but the desktop reads the real one.
    fn file() -> Outcome<PathBuf> {
        let config = env::var_os(if package::sandboxed() { "HOST_XDG_CONFIG_HOME" } else { "XDG_CONFIG_HOME" });
        let home = || env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"));
        let config = config.map(PathBuf::from).or_else(home).ok_or("no home folder")?;
        Ok(config.join("autostart").join(format!("{ID}.desktop")))
    }

    fn line() -> io::Result<String> {
        let quoted = |word: &String| {
            let word = word.replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('$', "\\\\$");
            format!("\"{}\"", word.replace('`', "\\\\`").replace('%', "%%"))
        };
        Ok(package::program()?.iter().map(quoted).collect::<Vec<_>>().join(" "))
    }

    pub fn is_on() -> Outcome<bool> {
        match fs::read_to_string(file()?) {
            Ok(entry) => Ok(is_live(&entry)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(text(e)),
        }
    }

    pub fn set(on: bool) -> Outcome<()> {
        let file = file()?;
        let done = if on {
            fs::create_dir_all(file.parent().unwrap()).and_then(|_| {
                let exec = line()?;
                fs::write(&file, format!("[Desktop Entry]\nType=Application\nName=Desktop Goose Unleashed\nExec={exec}\nTerminal=false\n"))
            })
        } else {
            fs::remove_file(&file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        };
        done.map_err(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_the_desktop_switched_off_starts_nothing() {
        let entry = |line: &str| format!("[Desktop Entry]\nType=Application\n{line}\nTerminal=false\n");
        assert!(is_live(&entry("Exec=goose")));
        assert!(is_live(&entry("Hidden=false\nX-GNOME-Autostart-enabled=true")));
        assert!(!is_live(&entry("Hidden=true")));
        assert!(!is_live(&entry("X-GNOME-Autostart-enabled = false")));
    }
}
