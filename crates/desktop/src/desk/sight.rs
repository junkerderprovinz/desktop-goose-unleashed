//! Lets the brains see the windows of this computer and make pictures. The tool servers they start for it are this
//! same program.

use goose_brain::Host;

use crate::desk::{Outcome, text};

/// Gives the brains the commands that end in [`serve`] and [`goose_brain::relay`].
pub fn offer(host: Host) -> Host {
    let Ok(mut program) = system::program() else { return host };
    let command = program.remove(0);
    let with = |job: &str| [&program[..], &[job.into()]].concat();
    host.with_sight(command.clone(), with("--sight"), system::session()).with_relay(command, with("--easel"))
}

#[cfg(windows)]
pub fn serve() -> Outcome<()> {
    goose_sight::serve().map_err(text)
}

#[cfg(not(windows))]
pub fn serve() -> Outcome<()> {
    goose_sight::serve(knightsight::start).map_err(text)
}

#[cfg(not(target_os = "linux"))]
mod system {
    use std::{env, io};

    pub fn program() -> io::Result<Vec<String>> {
        Ok(vec![env::current_exe()?.display().to_string()])
    }

    pub fn session() -> Vec<(String, String)> {
        vec![]
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::env;

    use crate::desk::package;
    pub use crate::desk::package::program;

    /// What KnightSight needs to open on the user's screen. Several agents start a tool server
    /// with hardly any variables, so these are named.
    pub fn session() -> Vec<(String, String)> {
        const SCREEN: &[&str] = &[
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "DISPLAY",
            "XAUTHORITY",
            "WAYLAND_DISPLAY",
            "XDG_SESSION_TYPE",
            "XDG_CURRENT_DESKTOP",
            "APPIMAGE_EXTRACT_AND_RUN",
        ];
        // The agents run outside a Flatpak, where all but the first have other values.
        let names = if package::sandboxed() { &SCREEN[..1] } else { SCREEN };
        names.iter().filter_map(|name| Some((name.to_string(), env::var(name).ok()?))).collect()
    }
}

/// The KnightSight that comes with the goose.
#[cfg(not(windows))]
mod knightsight {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    use std::{env, io, thread};

    /// Starts it and waits a moment, because it ends at once when something is missing.
    pub fn start() -> io::Result<()> {
        let mut command = command()?;
        // The standard output belongs to the brain.
        let mut running = command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        for _ in 0..20 {
            thread::sleep(Duration::from_millis(100));
            match running.try_wait()? {
                Some(end) if end.success() => return Ok(()),
                Some(end) => return Err(io::Error::other(format!("{NEEDS} ({end})"))),
                None => {}
            }
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    const NEEDS: &str = "KnightSight.app is missing or damaged";

    #[cfg(target_os = "macos")]
    fn command() -> io::Result<Command> {
        let mut open = Command::new("open");
        open.arg(env::current_exe()?.with_file_name("../Resources/KnightSight.app"));
        Ok(open)
    }

    #[cfg(target_os = "linux")]
    const NEEDS: &str = "it needs WebKitGTK 4.1 and GStreamer";

    #[cfg(target_os = "linux")]
    fn command() -> io::Result<Command> {
        use std::os::unix::process::CommandExt;

        use crate::desk::{ID, package};

        let mut folder = env::current_exe()?.with_file_name("../share/desktop-goose-unleashed/knightsight");
        if package::sandboxed() {
            // A sandbox of its own stays open when this one ends with the task.
            let mut outside = Command::new("flatpak-spawn");
            outside.args(["--host", "flatpak", "run", "--socket=wayland", "--env=GDK_BACKEND=wayland,x11"]);
            outside.arg(format!("--command={}", folder.join("KnightSight").display())).arg(ID);
            return Ok(outside);
        }
        if env::var_os("APPDIR").is_some() {
            // The mount of the AppImage is gone as soon as this process ends.
            let own = dirs::cache_dir().ok_or_else(|| io::Error::other("there is no home folder"))?;
            let own = own.join("desktop-goose-unleashed/knightsight");
            std::fs::create_dir_all(&own)?;
            let mut copy = Command::new("cp");
            package::leave_appimage(&mut copy);
            let done = copy.arg("-R").arg(folder.join(".")).arg(&own).stdout(Stdio::null()).status()?;
            if !done.success() {
                return Err(io::Error::other(format!("{} cannot be written", own.display())));
            }
            folder = own;
        }
        let mut program = Command::new(folder.join("KnightSight"));
        package::leave_appimage(&mut program);
        // The goose asks for X11 on Wayland, and the end of a task ends the whole group of its agent.
        program.env_remove("GDK_BACKEND").process_group(0);
        Ok(program)
    }
}
