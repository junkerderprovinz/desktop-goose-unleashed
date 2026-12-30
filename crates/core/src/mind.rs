//! What moves her: where to go next, how fast, and which idea comes up.

use kurbo::{Point, Size, Vec2};

use crate::figure::{Act, STRIDE};
use crate::pranks;
use crate::raccoon;
use crate::script::next_frame;
use crate::settings::{Helper, Rate};
use crate::stage::Id;
use crate::world::{Play, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Peek {
    Side,
    Below,
}

/// What everybody can see of the thing she is up to. The script behind it is in [`Play`].
#[derive(Default)]
pub(crate) struct Errand {
    pub peek: Option<Peek>,
    pub knife: bool,
    /// The thing in her beak or his hand.
    pub held: Option<Id>,
    /// She has the pointer.
    pub pointer: bool,
    /// Pushing a window along.
    pub shoving: bool,
    /// The loop that sounds like the thing dragged along, one of [`crate::sound::DRAGS`].
    pub drags: Option<&'static str>,
    /// Standing there until somebody answers.
    pub waiting: bool,
    pub chasing: bool,
    /// Backing off or charging at the pointer on steroids.
    pub rampage: bool,
    pub backwards: bool,
    /// Keeps looking the same way wherever she walks.
    pub steady: bool,
    /// Sitting on the pointer until it hatches.
    pub brooding: bool,
    /// Pixels per second, if not the usual ones.
    pub pace: Option<f64>,
    /// How the raccoon holds himself, whatever his feet do.
    pub posture: Option<raccoon::Pose>,
    /// What the raccoon has on his head instead of a hat.
    pub topped: Option<&'static str>,
}

/// The pranks still to come. Every allowed one is due once before any of them comes back.
#[derive(Default)]
pub(crate) struct Program {
    left: Vec<&'static str>,
    last: &'static str,
}

#[derive(PartialEq, Eq)]
enum Idea {
    Prank,
    Charge,
}

const CHARGE_MS: f64 = 15_000.;
const BITE_MS: f64 = 1400.;

impl World {
    pub(crate) fn rampage(&self) -> bool {
        self.errand.as_ref().is_some_and(|e| e.rampage)
    }

    pub(crate) fn near_side(&self) -> f64 {
        if self.middle() < self.size.width / 2. { -1. } else { 1. }
    }

    /// A place out of sight on one side.
    pub(crate) fn beyond(&self, side: f64) -> Point {
        let x = if side < 0. { -self.width() - 20. } else { self.size.width + 20. };
        Point::new(x, held(self.g.at.y, 120., self.size.height - self.height() - 120.))
    }

    pub(crate) fn way_back_in(&mut self, side: f64) -> Point {
        let way = self.size.width * self.between(0.2, 0.55);
        let x = if side < 0. { way } else { self.size.width - self.width() - way };
        let y = self.g.at.y + self.between(-80., 80.);
        Point::new(x, held(y, 60., self.size.height - self.height() - 120.))
    }

    pub(crate) fn random_spot(&mut self) -> Point {
        // On St Martin's Day a goose has every reason to keep out of sight.
        if self.is_goose() && self.settings.special_days && (self.moment.month, self.moment.day) == (11, 11) {
            let x = if self.near_side() < 0. { -self.width() * 0.55 } else { self.size.width - self.width() * 0.45 };
            return Point::new(x, self.g.at.y);
        }
        // The desktop drawn in the preview has a taskbar.
        let bottom = if self.tasks.demo { 90. } else { 30. };
        let x = 20. + self.between(0., self.size.width - self.width() - 40.);
        let y = 60. + self.between(0., self.size.height - self.height() - 60. - bottom);
        Point::new(x, y)
    }

    /// In quiet mode the helper waits in the corner above the taskbar.
    pub(crate) fn corner(&self) -> Point {
        Point::new(self.size.width - self.width() - 24., self.size.height - self.height() - 56.)
    }

    /// How much longer or shorter than usual she rests.
    pub(crate) fn patience(&self) -> f64 {
        match self.settings.rate {
            Rate::Rare => 2.5,
            Rate::Normal => 1.,
            Rate::Often => 0.4,
        }
    }

    /// How likely an idea comes to her wherever she stops.
    fn mischief(&self) -> f64 {
        match self.settings.rate {
            Rate::Rare => 0.2,
            Rate::Normal => 0.65,
            Rate::Often => 1.,
        }
    }

    pub(crate) fn speed(&self) -> f64 {
        if self.open || self.quiet() {
            return 170.;
        }
        let steroids = |wild, normal| if self.wild() { wild } else { normal };
        match &self.errand {
            Some(e) if e.rampage => 480.,
            Some(e) if e.chasing => 320.,
            Some(Errand { pace: Some(pace), .. }) => *pace,
            // Every step backwards is a tug.
            Some(e) if e.backwards => steroids(190., 95.) * (0.4 + 1.2 * crate::motion::wave(self.g.walked / STRIDE).powi(2)),
            _ => steroids(200., 75.),
        }
    }

    /// One step towards the target. Says whether she got there.
    fn go(&mut self, target: Point) -> bool {
        let way = target - self.g.at;
        let far = way.hypot();
        if far < 2. {
            self.g.target = None;
            self.g.arrived = true;
            self.act(Act::Idle, None);
            return true;
        }
        // Sir Booh glides to a halt instead of stopping dead.
        let brake = if self.is_booh() && !self.rampage() { (far / 110.).clamp(0.22, 1.) } else { 1. };
        let step = far.min(self.speed() * brake * self.dt);
        self.g.at += way / far * step;
        let errand = self.errand.as_ref();
        let ahead = if errand.is_some_and(|e| e.backwards) { -1. } else { 1. };
        let looks_away = errand.is_some_and(|e| e.peek.is_some() || e.steady);
        self.g.walked += step * ahead;
        self.g.heading = way.atan2();
        if way.x.abs() > 1. && !looks_away {
            self.g.dir = way.x.signum() * ahead;
        }
        self.act(Act::Walk, None);
        false
    }

    /// Says one of her words, or his, and jumps up if something startled her.
    pub(crate) fn honk(&mut self) {
        self.act(Act::Honk, Some(450.));
        let (words, take) = match self.who {
            Some(Helper::Booh) => ("boos", Some("boo")),
            Some(Helper::Raccoon) => ("chitters", Some("chitter")),
            _ => ("honks", None),
        };
        if self.silent() {
            let word = self.deal_text(words);
            self.whisper(word, 1000.);
        }
        match take {
            Some(take) => self.take_of(take, 4, 1.),
            None => self.voice_of_hers(1.),
        }
    }

    pub(crate) fn startle(&mut self) {
        self.honk();
        if !self.calm {
            self.g.startled = self.now;
        }
    }

    pub(crate) fn speak(&mut self) {
        if self.g.act == Act::Idle {
            self.act(Act::Honk, Some(450.));
        }
        match self.who {
            Some(Helper::Booh) => self.take_of("hoo", 3, 0.7),
            Some(Helper::Raccoon) => self.take_of("chirp", 3, 0.7),
            _ => self.voice_of_hers(1.),
        }
    }

    fn next_prank(&mut self) -> Option<&'static str> {
        let who = self.who?;
        let wild = if self.wild() { pranks::wild_of(who) } else { &[] };
        let works = |id: &&str| match *id {
            "windows" => self.moves_windows,
            "tilt" => self.copies_screen,
            _ => true,
        };
        let all = pranks::of(who).iter().chain(wild).copied();
        let allowed: Vec<_> = all.filter(works).filter(|id| self.settings.allows(id)).collect();
        let program = &mut self.program;
        program.left.retain(|id| allowed.contains(id));
        if program.left.is_empty() {
            let often = |id: &&'static str| if pranks::EVERYDAY.contains(id) { 2 } else { 1 };
            program.left = allowed.iter().flat_map(|id| std::iter::repeat_n(*id, often(id))).collect();
            self.rng.shuffle(&mut program.left);
        }
        let i = program.left.iter().position(|id| *id != program.last).unwrap_or(0);
        program.last = if program.left.is_empty() { return None } else { program.left.remove(i) };
        Some(program.last)
    }
}

/// Like clamp, but the lower end wins on a screen too small for both.
pub(crate) fn held(v: f64, lo: f64, hi: f64) -> f64 {
    v.min(hi).max(lo)
}

/// Where on the screen something of that size has all of its room, as near to `at` as it gets.
pub(crate) fn kept(at: Point, size: Size, screen: Size) -> Point {
    Point::new(held(at.x, 0., screen.width - size.width), held(at.y, 0., screen.height - size.height))
}

/// Lets her take a step, or gives her an idea once she has stood around long enough.
pub(crate) fn live(play: &Play) {
    let idea = play.with(|w| {
        if let Some(target) = w.g.target {
            return if w.go(target) { arrive(w) } else { None };
        }
        if w.open || w.errand.is_some() || w.bubble.is_some() {
            return None;
        }
        w.g.pause -= w.dt * 1000.;
        if !w.quiet() {
            if w.g.pause <= 0. {
                w.g.target = Some(w.random_spot());
            }
            return None;
        }
        // The corner is home, and only the pranks switched back on get her out of it.
        let home = w.corner();
        if home.distance(w.g.at) > 4. {
            w.g.target = Some(home);
        } else if w.g.pause <= 0. {
            w.g.pause = w.between(20_000., 60_000.) * w.patience();
            return Some(Idea::Prank);
        }
        None
    });
    match idea {
        Some(Idea::Charge) => rampage(play),
        Some(Idea::Prank) => {
            if let Some(id) = play.with(World::next_prank) {
                pranks::start(play, id);
            }
        }
        None => {}
    }
}

// How long she stays, and whether something comes to her mind here.
fn arrive(w: &mut World) -> Option<Idea> {
    if w.quiet() && w.corner().distance(w.g.at) < 4. {
        // From there all of them look at the middle of the screen. The picture Sir Booh stands in looks to the left as it is.
        w.g.dir = if w.is_booh() { 1. } else { -1. };
    }
    if w.open || w.errand.is_some() {
        return None;
    }
    let patience = w.patience();
    if w.quiet() {
        w.g.pause = w.between(20_000., 60_000.) * patience;
        return None;
    }
    if w.wild() && w.settings.allows("chase") && w.chance(0.5) {
        return Some(Idea::Charge);
    }
    let rush = if w.wild() { 4. } else { 1. };
    w.g.pause = w.between(1500., 5500.) / rush * patience;
    w.chance(w.mischief()).then_some(Idea::Prank)
}

/// On steroids: back off to the far corner, then charge at the pointer.
pub(crate) fn rampage(play: &Play) {
    play.perform(|play| async move {
        let corner = play.with(|w| {
            let far = |at: f64, half: f64, near: f64, end: f64| if at < half { end } else { near };
            w.errand.as_mut().unwrap().rampage = true;
            let Vec2 { x: right, y: low } = w.size.to_vec2() - Vec2::new(w.width() + 30., w.height() + 90.);
            Point::new(far(w.pointer.x, w.size.width / 2., 30., right), far(w.pointer.y, w.size.height / 2., 60., low))
        });
        play.walk_to(corner).await;
        let haunts = play.with(|w| {
            w.g.dir = if w.pointer.x < w.g.at.x { -1. } else { 1. };
            let threat = w.deal_text("threats");
            w.shout(threat, 2600.);
            if w.is_goose() {
                w.sound("knife");
            }
            w.is_booh()
        });
        play.wait(1500.).await;
        play.sound(if haunts { "gust" } else { "wings" });
        charge(&play).await;
        play.with(|w| {
            w.errand.as_mut().unwrap().rampage = false;
            w.g.target = None;
            w.g.pause = 4000.;
            if !haunts {
                w.act(Act::Honk, Some(900.));
                w.speak();
                let line = w.deal_text("punchlines");
                w.shout(line, 2400.);
            }
        });
        if haunts {
            scare(&play);
        }
    });
}

// Catching up with the pointer earns it a bite, and the hunt goes on until time is up.
async fn charge(play: &Play) {
    let until = play.now() + CHARGE_MS;
    let mut bitten = f64::MIN;
    play.with(|w| w.g.arrived = false);
    while !play.with(|w| w.g.arrived || w.now > until) {
        play.with(|w| {
            let at = w.pointer - Vec2::new(w.width(), w.height()) / 2.;
            let prey = Point::new(held(at.x, 0., w.size.width - w.width()), held(at.y, 0., w.size.height - w.height()));
            w.g.target = Some(prey);
            if prey.distance(w.g.at) < 90. && w.now - bitten > BITE_MS {
                bitten = w.now;
                if w.is_booh() { w.sound_at("cackle", 0.6) } else { w.sound("snap") }
            }
        });
        next_frame().await;
    }
}

/// Sir Booh blows himself up.
pub(crate) fn scare(play: &Play) {
    play.with(|w| {
        w.act(Act::Honk, Some(1600.));
        w.g.size = 2.8;
        let text = w.text("bigBoo");
        w.shout(text, 1600.);
        w.sound("bigboo");
    });
    let me = play.clone();
    play.aside(async move {
        me.wait(1500.).await;
        me.with(|w| w.g.size = 1.);
    });
}

/// Settings came in, and some of them change what she is up to.
pub(crate) fn follow(play: &Play, was: (Option<Helper>, crate::settings::Mode)) {
    let (who, mode) = play.with(|w| (w.settings.helper, w.settings.mode));
    if who != was.0 && who.is_some() {
        play.drop_everything();
        play.with(|w| {
            w.hum("wind", 0., 0.5);
            w.who = who;
        });
    }
    if mode == was.1 {
        return;
    }
    play.drop_everything();
    let chase = play.with(|w| {
        w.g.pause = 300.;
        if w.quiet() && !w.open {
            w.g.target = Some(w.corner());
        }
        w.wild() && w.settings.allows("chase") && !w.asks()
    });
    if chase {
        rampage(play);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{goose, settings};
    use crate::shell::Input;

    fn minutes(goose: &mut Goose, minutes: usize, mut each: impl FnMut(&Goose)) {
        for _ in 0..minutes * 3750 {
            goose.step(16.);
            each(goose);
        }
    }

    /// How often she pecks within an hour, with nothing else on her mind.
    fn pecks(mode: &str, rate: &str) -> usize {
        let all = pranks::of(Helper::Goose).iter().chain(pranks::wild_of(Helper::Goose)).chain(&["chase"]);
        let pranks: HashMap<_, _> = all.map(|id| (*id, *id == "peck")).collect();
        let mut goose = goose(json!({ "mode": mode, "rate": rate, "pranks": pranks, "sleepy": false }));
        let (mut count, mut was) = (0, false);
        minutes(&mut goose, 60, |goose| {
            let pecks = goose.play.with(|w| w.g.act == Act::Peck);
            count += usize::from(pecks && !was);
            was = pecks;
        });
        count
    }

    #[test]
    fn how_often_she_has_an_idea_follows_the_setting() {
        for mode in ["normal", "quiet"] {
            let [rare, normal, often] = ["rare", "normal", "often"].map(|rate| pecks(mode, rate) as f64);
            assert!(rare > 0. && normal > 1.5 * rare && often > 1.5 * normal, "{mode}: {rare} {normal} {often}");
        }
    }

    #[test]
    fn how_long_she_rests_after_a_prank_follows_the_setting() {
        let rest = |rate: &str| {
            let goose = goose(json!({ "rate": rate, "pranks": { "chase": false } }));
            goose.play.with(|w| w.g.pause = 0.);
            goose.play.perform(|_| async {});
            goose.play.go_on();
            goose.play.with(|w| w.g.pause)
        };
        assert!(rest("rare") > 2. * rest("normal") && rest("normal") > 2. * rest("often"));
    }

    #[test]
    fn only_a_goose_hides_on_st_martins_day() {
        let hides = |helper: &str| {
            let goose = goose(json!({ "helper": helper }));
            goose.play.with(|w| {
                (w.moment.month, w.moment.day) = (11, 11);
                let edge = |w: &mut World| w.random_spot().x < 0. || w.random_spot().x > w.size.width - w.width();
                (0..20).all(|_| edge(w))
            })
        };
        assert_eq!((hides("goose"), hides("booh")), (true, false));
    }

    #[test]
    fn she_has_no_ideas_the_system_does_not_allow() {
        let ideas = |windows, screen| {
            let goose = goose(json!({ "mode": "steroids" }));
            goose.play.with(|w| {
                (w.moves_windows, w.copies_screen) = (windows, screen);
                let ideas: Vec<_> = (0..200).filter_map(|_| w.next_prank()).collect();
                (ideas.contains(&"windows"), ideas.contains(&"tilt"))
            })
        };
        assert_eq!((ideas(true, true), ideas(false, true), ideas(true, false)), ((true, true), (false, true), (true, false)));
    }

    #[test]
    fn a_change_of_her_mischief_starts_a_new_round() {
        for change in [json!({ "mode": "steroids" }), json!({ "helper": "booh" }), json!({ "pranks": { "egg": false } })] {
            let mut goose = goose(json!({}));
            let left = |goose: &Goose| goose.play.with(|w| w.program.left.len());
            goose.play.with(World::next_prank);
            goose.input(Input::Settings(Box::new(settings(json!({ "volume": 20 })))));
            assert!(left(&goose) > 0);
            goose.input(Input::Settings(Box::new(settings(change))));
            assert_eq!(left(&goose), 0);
        }
    }
}
