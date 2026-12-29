use crate::settings::{Helper, minutes_of};
use crate::shell::Cue;
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mouth {
    Boo,
    Laugh,
    Talk,
}

// The mouths of Sir Booh and the raccoon follow their voices, also with the sound turned off.
fn mouth_of(name: &str) -> Option<(Mouth, f64)> {
    Some(match name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '-') {
        "boo" => (Mouth::Boo, 750.),
        "bigboo" => (Mouth::Boo, 900.),
        "hoo" | "chirp" => (Mouth::Talk, 500.),
        "chitter" => (Mouth::Talk, 850.),
        "cackle" => (Mouth::Laugh, 1600.),
        "giggle" => (Mouth::Laugh, 1350.),
        "moan" => (Mouth::Boo, 1800.),
        _ => return None,
    })
}

/// What goes on for as long as somebody pulls or pushes the thing.
pub(crate) const DRAGS: [&str; 5] = ["drag-bin", "drag-safe", "drag-window", "drag-paper", "brushes"];

impl World {
    pub(crate) fn audible(&self) -> bool {
        self.settings.sound && !self.aside && (self.now < self.tried || !self.night())
    }

    fn night(&self) -> bool {
        let [from, to] = &self.settings.night_hours;
        let (true, Some(from), Some(to)) = (self.settings.night, minutes_of(from), minutes_of(to)) else {
            return false;
        };
        let now = self.moment.minute;
        if from <= to { from <= now && now < to } else { now >= from || now < to }
    }

    pub(crate) fn cue(&mut self, cue: Cue) {
        if self.audible() {
            self.effects.push(crate::Effect::Sound(cue));
        }
    }

    pub(crate) fn sound(&mut self, name: &str) {
        self.sound_at(name, 1.);
    }

    pub(crate) fn sound_at(&mut self, name: &str, level: f64) {
        if let Some((mouth, ms)) = mouth_of(name) {
            self.voice = Some((mouth, self.now + ms));
        }
        self.cue(Cue::Clip { name: name.into(), level });
    }

    /// A task is done, or there is news.
    pub(crate) fn chime(&mut self) {
        if self.settings.done_sound != "none" {
            self.sound(&format!("done-{}", self.settings.done_sound));
        }
    }

    pub(crate) fn voice_of_hers(&mut self, pitch: f64) {
        self.cue(Cue::Honk { pitch });
    }

    /// One of several takes of the same noise.
    pub(crate) fn take_of(&mut self, name: &str, takes: u32, level: f64) {
        let take = self.rng.u32(1..=takes);
        self.sound_at(&format!("{name}-{take}"), level);
    }

    pub(crate) fn hum(&mut self, name: &'static str, level: f64, ease: f64) {
        let was = self.loops.get(name).copied().unwrap_or(0.);
        if was == level || (was == 0. && !self.audible()) {
            return;
        }
        self.loops.insert(name, level);
        self.effects.push(crate::Effect::Sound(Cue::Loop { name, level, ease }));
    }

    pub(crate) fn snore(&mut self, level: f64, ease: f64) {
        let his = self.who == Some(Helper::Raccoon);
        self.hum("snore", if his { 0. } else { level }, ease);
        self.hum("snore-raccoon", if his { level } else { 0. }, ease);
    }

    pub(crate) fn mouth(&self) -> Option<Mouth> {
        self.voice.filter(|(_, until)| self.now < *until).map(|(mouth, _)| mouth)
    }

    pub(crate) fn volume(&mut self) {
        let level = if self.settings.sound && !self.aside { self.settings.volume / 120. } else { 0. };
        self.effects.push(crate::Effect::Sound(Cue::Volume(level)));
    }
}
