//! The window somebody works in, which the goose shoves around or leaves alone. All places are in pixels.

use std::collections::HashMap;

use goose_core::kurbo::Rect;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
// A Mac shows full screen apps in a space of their own, where the goose never goes, and
// lets nobody move the windows of others without asking the user first.
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;

pub use system::shift;
#[cfg(target_os = "linux")]
pub use system::{activate, idle, pointer, shape, shared_settings, stand_apart, take};

/// The window in front, unless it belongs to one of our processes, is maximized or part of the desktop.
pub fn find(ours: &[u32]) -> Option<(u64, Rect)> {
    let id = system::front(ours)?;
    Some((id, system::rect(id).filter(|_| !system::maximized(id))?))
}

/// Notices when something fills the whole screen, such as a film, and when a game is running on it.
#[derive(Default)]
pub struct Cinema {
    last: Option<u64>,
    /// The windows of the last look, and whether each one belongs to a game.
    seen: HashMap<u64, bool>,
}

impl Cinema {
    /// The film goes on while somebody types on another screen, so the last window on this one counts.
    pub fn is_open(&mut self, screen: Rect, ours: &[u32]) -> bool {
        let here = |id: &u64| system::rect(*id).is_some_and(|rect| screen.contains(rect.center()));
        self.last = system::front(ours).filter(here).or(self.last);
        self.last.is_some_and(|id| system::full_screen(id, screen)) || self.is_game_on(system::shown().into_iter().filter(here))
    }

    /// A game starts with a small window or stays in one, and somebody plays all the same.
    fn is_game_on(&mut self, windows: impl Iterator<Item = u64>) -> bool {
        self.seen = windows.map(|id| (id, self.seen.get(&id).copied().unwrap_or_else(|| system::is_game(id)))).collect();
        self.seen.values().any(|game| *game)
    }
}

#[cfg(not(target_os = "macos"))]
fn covers(window: Rect, screen: Rect) -> bool {
    window.x0 <= screen.x0 && window.y0 <= screen.y0 && window.x1 >= screen.x1 && window.y1 >= screen.y1
}

#[cfg(not(target_os = "macos"))]
fn comes_from_a_game_store(program: &str) -> bool {
    const LIBRARIES: [&str; 8] = [
        "/steamapps/common/",
        "/epic games/",
        "/gog galaxy/games/",
        "/gog games/",
        "/xboxgames/",
        "/ubisoft game launcher/games/",
        "/ea games/",
        "/riot games/",
    ];
    // The stores put themselves there too, and sell a few programs people work with next to the games.
    const OTHERS: [&str; 12] = [
        "launcher/",
        "epic online services/",
        "ue_",
        "riot client/",
        "wallpaper_engine/",
        "blender/",
        "krita/",
        "aseprite/",
        "obs studio/",
        "soundpad/",
        "lossless scaling/",
        "steamvr/",
    ];
    let program = program.replace('\\', "/").to_lowercase();
    let inside = LIBRARIES.iter().find_map(|library| program.split_once(library));
    inside.is_some_and(|(_, name)| !OTHERS.iter().any(|other| name.starts_with(other)))
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;

    #[test]
    fn whatever_a_store_installed_as_a_game_is_one() {
        for path in [
            r"D:\SteamLibrary\steamapps\common\Pond Hero\Pond\Binaries\Win64\Pond.exe",
            r"D:\Epic Games\PondHero\Pond.exe",
            r"D:\XboxGames\Pond Hero\Content\Pond.exe",
            r"D:\GOG Games\Pond Hero\pond.exe",
            "/home/duck/.local/share/Steam/steamapps/common/Pond Hero/pond",
        ] {
            assert!(comes_from_a_game_store(path), "{path}");
        }
    }

    #[test]
    fn programs_and_the_stores_themselves_are_no_games() {
        for path in [
            r"D:\Steam\steam.exe",
            r"D:\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe",
            r"D:\Epic Games\UE_5.6\Engine\Binaries\Win64\UnrealEditor.exe",
            r"D:\SteamLibrary\steamapps\common\wallpaper_engine\wallpaper64.exe",
            r"D:\SteamLibrary\steamapps\common\Blender\blender.exe",
            "/usr/bin/kate",
        ] {
            assert!(!comes_from_a_game_store(path), "{path}");
        }
    }
}
