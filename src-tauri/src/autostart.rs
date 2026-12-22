//! Lets the goose come up together with the computer.

type Outcome<T> = Result<T, String>;

#[tauri::command(async)]
pub fn autostart_get() -> Outcome<bool> {
    system::is_on()
}

#[tauri::command(async)]
pub fn autostart_set(on: bool) -> Outcome<()> {
    system::set(on)
}

#[cfg(not(target_os = "linux"))]
mod system {
    use super::Outcome;

    fn entry() -> Outcome<auto_launch::AutoLaunch> {
        let program = std::env::current_exe().map_err(|e| e.to_string())?;
        auto_launch::AutoLaunchBuilder::new()
            .set_app_name("Desktop Goose Unleashed")
            .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser)
            .set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent)
            .set_app_path(&program.display().to_string())
            .build()
            .map_err(|e| e.to_string())
    }

    pub fn is_on() -> Outcome<bool> {
        entry()?.is_enabled().map_err(|e| e.to_string())
    }

    pub fn set(on: bool) -> Outcome<()> {
        let entry = entry()?;
        if on { entry.enable() } else { entry.disable() }.map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;
    use std::{env, fs, io};

    use super::Outcome;
    use crate::host;

    const NAME: &str = "io.github.junkerderprovinz.desktop_goose_unleashed";

    // A Flatpak sees a folder of its own as the place for settings, but the desktop reads the real one.
    fn file() -> Outcome<PathBuf> {
        let config = env::var_os(if host::sandboxed() { "HOST_XDG_CONFIG_HOME" } else { "XDG_CONFIG_HOME" });
        let home = || env::var_os("HOME").map(|home| PathBuf::from(home).join(".config"));
        let config = config.map(PathBuf::from).or_else(home).ok_or("no home folder")?;
        Ok(config.join("autostart").join(format!("{NAME}.desktop")))
    }

    // An AppImage runs from a mount that is gone after a restart, so its own file is started.
    fn line() -> Outcome<String> {
        if host::sandboxed() {
            return Ok(format!("flatpak run {NAME}"));
        }
        let program = match env::var_os("APPIMAGE") {
            Some(image) => PathBuf::from(image),
            None => env::current_exe().map_err(|e| e.to_string())?,
        };
        let path = program.display().to_string().replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('$', "\\\\$");
        Ok(format!("env GDK_BACKEND=x11 \"{}\"", path.replace('`', "\\\\`").replace('%', "%%")))
    }

    pub fn is_on() -> Outcome<bool> {
        Ok(file()?.exists())
    }

    pub fn set(on: bool) -> Outcome<()> {
        let file = file()?;
        let done = if on {
            fs::create_dir_all(file.parent().unwrap()).and_then(|_| {
                let exec = line().map_err(io::Error::other)?;
                fs::write(&file, format!("[Desktop Entry]\nType=Application\nName=Desktop Goose Unleashed\nExec={exec}\nTerminal=false\n"))
            })
        } else {
            fs::remove_file(&file).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) })
        };
        done.map_err(|e| e.to_string())
    }
}
