//! Everything she gets up to on her own, and the toys she is given.

mod basics;
pub(crate) mod hats;
pub(crate) mod loot;
mod nonsense;
mod party;
mod paws;
pub(crate) mod scraps;
mod spree;
mod toys;
pub(crate) mod wild;

pub(crate) use basics::{run_for, throw_stick, tidy_up};
pub(crate) use toys::{ball, cage, crumbs, jealous, laser};

use crate::settings::Helper;
use crate::shell::MenuAct;
use crate::world::Play;

/// The ones that come up twice as often.
pub(crate) const EVERYDAY: [&str; 4] = ["shout", "peck", "note", "meme"];

pub(crate) fn of(who: Helper) -> &'static [&'static str] {
    match who {
        Helper::Goose => &[
            "shout",
            "note",
            "meme",
            "peek",
            "peck",
            "mouse",
            "windows",
            "mud",
            "egg",
            "fetch",
            "feather",
            "nap",
            "goslings",
            "flock",
            "ceiling",
            "scribble",
            "photo",
            "dialog",
            "visit",
            "ball",
            "eggball",
            "duck",
            "puddle",
            "brood",
            "newspaper",
        ],
        Helper::Booh => &["shout", "meme", "peek", "peck", "lights", "vanish", "fog", "giggle", "photo", "dialog", "visit"],
        Helper::Raccoon => &[
            "shout", "meme", "peek", "peck", "mouse", "tub", "bin", "shells", "climb", "glass", "torch", "safe", "windows", "fetch", "nap",
            "photo", "dialog", "visit", "ball",
        ],
    }
}

/// Only on steroids, and each can still be switched off.
pub(crate) fn wild_of(who: Helper) -> &'static [&'static str] {
    match who {
        Helper::Goose => &["crack", "hostage", "army", "tilt", "graffiti", "tantrum"],
        Helper::Booh => &["poltergeist", "behind", "editor", "castle", "party"],
        Helper::Raccoon => &["heist", "avalanche", "foam", "pots", "coffee", "hostage", "graffiti"],
    }
}

pub(crate) fn toys_of(who: Helper) -> &'static [MenuAct] {
    match who {
        Helper::Goose | Helper::Raccoon => &[MenuAct::Crumbs, MenuAct::Laser, MenuAct::Ball, MenuAct::Cage],
        Helper::Booh => &[MenuAct::Laser, MenuAct::Ball, MenuAct::Cage],
    }
}

pub(crate) fn start(play: &Play, id: &str) {
    match id {
        "shout" => play.with(|w| w.honk()),
        "peck" => basics::peck(play),
        "note" => scraps::fetch(play, false, scraps::note),
        "meme" => scraps::fetch(play, false, scraps::meme),
        "peek" => basics::peek(play),
        "mud" => basics::mud(play),
        "egg" => basics::egg(play),
        "mouse" => basics::steal_pointer(play, false),
        "hostage" => basics::steal_pointer(play, true),
        "windows" => basics::push_window(play),
        "fetch" => basics::fetch_stick(play),
        "feather" => nonsense::feather(play),
        "nap" => nonsense::nap(play),
        "goslings" => nonsense::goslings(play),
        "flock" => nonsense::flock(play),
        "ceiling" => nonsense::ceiling(play),
        "scribble" => nonsense::scribble(play),
        "photo" => nonsense::photo(play),
        "dialog" => nonsense::dialog(play),
        "visit" => nonsense::visit(play),
        "lights" => nonsense::lights(play),
        "vanish" => nonsense::vanish(play),
        "fog" => nonsense::fog(play),
        "giggle" => nonsense::giggle(play),
        "ball" => toys::ball(play),
        "eggball" => toys::eggball(play),
        "duck" => toys::duck(play),
        "puddle" => toys::puddle(play),
        "brood" => toys::brood(play),
        "newspaper" => toys::newspaper(play),
        "crack" => wild::crack(play),
        "army" => wild::army(play),
        "tilt" => wild::tilt(play),
        "graffiti" => wild::graffiti(play),
        "tantrum" => wild::tantrum(play),
        "poltergeist" => wild::poltergeist(play),
        "behind" => wild::behind(play),
        "editor" => wild::editor(play),
        "castle" => wild::castle(play),
        "party" => party::party(play),
        "tub" => loot::tub(play),
        "bin" => loot::bin(play),
        "shells" => loot::shells(play),
        "safe" => loot::safe(play),
        "climb" => paws::climb(play),
        "glass" => paws::glass(play),
        "torch" => paws::torch(play),
        "heist" => spree::heist(play),
        "avalanche" => spree::avalanche(play),
        "foam" => spree::foam(play),
        "pots" => spree::pots(play),
        "coffee" => spree::coffee(play),
        _ => {}
    }
}

/// Starts one somebody asked for. The oldest paper goes if there is no room for more.
pub(crate) fn show(play: &Play, id: &str) {
    let paper = matches!(id, "note" | "meme" | "photo" | "newspaper" | "dialog");
    play.with(|w| {
        if paper && scraps::cluttered(w) {
            scraps::clear_one(w);
        }
    });
    start(play, id);
}

/// Gives her a toy in place of whatever she is up to.
pub(crate) fn play_with(play: &Play, toy: fn(&Play)) {
    if play.with(|w| w.works()) {
        return;
    }
    if play.with(|w| w.open) {
        play.close_panel();
    }
    play.drop_everything();
    toy(play);
}
