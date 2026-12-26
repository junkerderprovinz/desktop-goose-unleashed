#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod brain;
mod clock;
mod desk;
mod files;
mod overlay;
mod paint;
mod sound;
mod stage;
mod store;
mod web;
mod words;

use std::process::ExitCode;

use desk::{ID, autostart, session, single};
use semver::Version;
use store::Store;
use web::Kind;

/// The installer, the update task and the brains start the program with arguments for a job without a window.
#[cfg_attr(not(windows), expect(unused_variables, reason = "only Windows has an installer with an update task"))]
fn job(args: &[&str], version: &Version) -> Option<Result<(), String>> {
    Some(match args {
        ["--autostart", on] => autostart::set(*on == "on"),
        ["--sight"] => desk::sight::serve(),
        #[cfg(windows)]
        ["--update"] => desk::update::installed::update(version, false),
        #[cfg(windows)]
        ["--update", "now"] => desk::update::installed::update(version, true),
        _ => return None,
    })
}

fn main() -> ExitCode {
    let context = tauri::generate_context!();
    let version = context.package_info().version.clone();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if let Some(done) = job(&args, &version) {
        return u8::from(done.is_err()).into();
    }
    // On Wayland an app may neither place its windows nor ask where the pointer is.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() {
        // Nothing else runs yet that could read the environment.
        unsafe { std::env::set_var("GDK_BACKEND", "x11,*") };
    }
    if let ["--window", name] = args[..] {
        if let Some(kind) = Kind::of(name) {
            web::page::run(kind, context);
        }
        return ExitCode::SUCCESS;
    }

    // Nobody would see her there, and she would keep the place of the one on the desktop in use.
    if session::is_hidden() {
        return ExitCode::SUCCESS;
    }
    let Some(place) = single::claim(ID) else { return ExitCode::SUCCESS };
    let (Some(home), Some(config)) = (store::home(), store::config_folder()) else {
        eprintln!("there is no folder for the settings");
        return ExitCode::FAILURE;
    };
    let restart = match overlay::run(Store::open(home), files::embedded(context), version, &config, place) {
        Ok(restart) => restart,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    if restart {
        tauri::process::restart(&tauri::Env::default());
    }
    ExitCode::SUCCESS
}
