//! Counts her steps, and has her knock on the glass when nobody has moved for a while.

use kurbo::Point;
use serde::{Deserialize, Serialize};

use crate::figure::{Act, Facing};
use crate::script::next_frame;
use crate::shell::Effect;
use crate::world::{Play, World};

const STEPS: &str = "goose-steps";
const PX_PER_METRE: f64 = 3780.;
const SAVE_MS: f64 = 10_000.;
const SLEEPY_MS: f64 = 10. * 60_000.;
const APPROACH_MS: f64 = 1800.;
/// Walked pixels per millisecond on the way to the glass: about three strides.
const APPROACH_PACE: f64 = 0.09;
/// When the knuckles land in the sound of it.
const KNOCKS: [f64; 3] = [0., 271., 543.];
const LEAN_MS: f64 = 150.;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
struct Steps {
    /// The midnight before them.
    day: f64,
    px: f64,
    told: bool,
}

pub(crate) struct Habits {
    steps: Steps,
    last: Point,
    saved: f64,
    pointer: Point,
    /// Since when the pointer lies still.
    still: f64,
    knocked: bool,
}

impl Habits {
    pub fn new(at: Point, pointer: Point, memory: &std::collections::HashMap<String, String>) -> Self {
        let mut habits = Self { steps: Steps::default(), last: at, saved: 0., pointer, still: 0., knocked: false };
        habits.recall(memory);
        habits
    }

    pub fn recall(&mut self, memory: &std::collections::HashMap<String, String>) {
        self.steps = memory.get(STEPS).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
    }
}

impl World {
    /// Counts how far she walks on the screen, and reports it once in the evening.
    pub(crate) fn count_steps(&mut self) {
        let h = &mut self.habits;
        if h.steps.day != self.moment.midnight {
            h.steps = Steps { day: self.moment.midnight, ..Steps::default() };
        }
        if self.g.act == Act::Walk {
            h.steps.px += h.last.distance(self.g.at);
        }
        h.last = self.g.at;
        if self.now - h.saved > SAVE_MS {
            h.saved = self.now;
            let value = serde_json::to_string(&h.steps).unwrap();
            self.effects.push(Effect::Keep { key: STEPS, value });
        }
        if !self.settings.steps || h.steps.told || self.moment.minute < 19 * 60 || self.errand.is_some() || !self.silent() {
            return;
        }
        let metres = (self.habits.steps.px / PX_PER_METRE).round();
        if metres < 1. {
            return;
        }
        self.habits.steps.told = true;
        let line = if metres >= 1000. {
            let n = format!("{:.1}", metres / 1000.).replace('.', &self.text("decimal"));
            self.words.text("stepsKm", &[("n", n.trim_end_matches('0').trim_end_matches(['.', ',', '٫']))])
        } else {
            self.words.text("stepsM", &[("n", &metres.to_string())])
        };
        self.shout(line, 4200.);
    }

    fn bored(&mut self) -> bool {
        let h = &mut self.habits;
        if self.pointer != h.pointer {
            (h.pointer, h.still, h.knocked) = (self.pointer, self.now, false);
        }
        // Under Wayland the pointer seems to lie still while somebody works in another window.
        let blind = self.can_quit && !self.real_pointer;
        let may = self.settings.sleepy && !self.settings.is_quiet() && !blind;
        let bored = may && !h.knocked && self.now - h.still >= SLEEPY_MS && !self.busy() && self.silent();
        self.habits.knocked |= bored;
        bored
    }
}

/// Nobody has moved the pointer for a long time, so she comes up close and knocks on the glass.
pub(crate) fn watch(play: &Play) {
    if !play.with(World::bored) {
        return;
    }
    play.perform(|play| async move {
        let _tidy = play.at_the_end(|play| {
            play.with(|w| {
                w.g.size = 1.;
                w.g.front = false;
                w.g.approaching = None;
                w.shaken = None;
            });
        });
        let middle = play.with(|w| Point::new((w.size.width - w.width()) / 2., (w.size.height - w.height()) / 2.));
        play.walk_to(middle).await;
        play.with(|w| w.g.dir = 1.);
        stride(&play, Facing::Toward).await;
        play.with(|w| w.g.front = true);
        play.wait(300.).await;
        play.with(|w| {
            w.sound("knock");
            w.shaken = Some(w.now);
            let line = w.deal_text("sleepy");
            w.whisper(line, 3000.);
        });
        let start = play.now();
        for at in KNOCKS {
            play.wait(start + at - play.now()).await;
            play.with(|w| w.g.leaning_in = w.now + LEAN_MS);
        }
        play.wait(start + 3000. - play.now()).await;
        play.with(|w| w.g.front = false);
        stride(&play, Facing::Away).await;
    });
}

// Walking up to the glass she grows slowly at first and fastest just before she arrives,
// and on the way back the other way round.
async fn stride(play: &Play, way: Facing) {
    let start = play.now();
    play.with(|w| w.g.approaching = Some(way));
    loop {
        let k = play.with(|w| {
            let k = ((w.now - start) / APPROACH_MS).min(1.);
            let near = if way == Facing::Toward { k } else { 1. - k };
            w.g.size = 1. + 1.6 * near * near;
            w.g.walked += w.dt * 1000. * APPROACH_PACE;
            k
        });
        if k >= 1. {
            break;
        }
        next_frame().await;
    }
    play.with(|w| w.g.approaching = None);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::goose::tests::goose;

    #[test]
    fn she_reports_her_steps_only_when_there_were_any() {
        let reports = |px: f64| {
            let goose = goose(json!({ "steps": true }));
            goose.play.with(|w| {
                w.moment.minute = 20 * 60;
                w.habits.steps = Steps { day: w.moment.midnight, px, told: false };
                w.count_steps();
                w.bubble.is_some()
            })
        };
        assert_eq!((reports(0.), reports(4. * PX_PER_METRE)), (false, true));
    }

    #[test]
    fn she_only_knocks_where_nobody_wants_quiet_and_she_can_tell_that_nobody_is_there() {
        let knocks = |mode: &str, real_pointer: bool, can_quit: bool| {
            let goose = goose(json!({ "mode": mode }));
            goose.play.with(|w| {
                (w.now, w.real_pointer, w.can_quit) = (SLEEPY_MS, real_pointer, can_quit);
                w.bored()
            })
        };
        assert!(knocks("normal", true, true) && knocks("normal", false, false));
        assert!(!knocks("quiet", true, true));
        // Under Wayland the pointer seems to lie still while somebody works in another window.
        assert!(!knocks("normal", false, true));
    }
}
