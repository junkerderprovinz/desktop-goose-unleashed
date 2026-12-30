//! What moves her: where to go next, how fast, and which idea comes up.

use std::collections::HashMap;

use kurbo::{Point, Size, Vec2};
use serde::{Deserialize, Serialize};

use crate::figure::{Act, STRIDE};
use crate::pranks;
use crate::raccoon;
use crate::script::next_frame;
use crate::settings::{Helper, Rate};
use crate::shell::Effect;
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

const PLACE: &str = "goose-place";
/// Whoever drops her this near to the corner means the corner.
const NEAR: f64 = 100.;

/// The place somebody gave her, by its distance to the nearest edges, so it fits a screen of any size.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(crate) struct Perch {
    right: bool,
    low: bool,
    x: f64,
    y: f64,
}

impl Perch {
    pub fn recall(memory: &HashMap<String, String>) -> Option<Self> {
        memory.get(PLACE).and_then(|text| serde_json::from_str(text).ok())
    }

    /// `room` is how far the corner of her frame can go.
    fn of(at: Point, room: Size) -> Self {
        let (right, low) = (at.x > room.width / 2., at.y > room.height / 2.);
        let gap = |at: f64, room: f64, far| if far { room - at } else { at };
        Self { right, low, x: gap(at.x, room.width, right), y: gap(at.y, room.height, low) }
    }

    fn on(self, room: Size) -> Point {
        let at = |gap: f64, room: f64, far| {
            let gap = held(gap, 0., room / 2.);
            if far { room - gap } else { gap }
        };
        Point::new(at(self.x, room.width, self.right), at(self.y, room.height, self.low))
    }
}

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

    /// In quiet mode the helper waits in the corner above the taskbar, unless somebody put her elsewhere.
    pub(crate) fn home(&self) -> Point {
        self.perch.map_or(self.corner(), |perch| perch.on(self.size - self.frame()))
    }

    fn corner(&self) -> Point {
        Point::new(self.size.width - self.width() - 24., self.size.height - self.height() - 56.)
    }

    /// Makes the place she was dropped at her home.
    pub(crate) fn settle(&mut self) {
        let at = self.g.at;
        self.perch = (at.distance(self.corner()) > NEAR).then(|| Perch::of(at, self.size - self.frame()));
        self.effects.push(Effect::Keep { key: PLACE, value: serde_json::to_string(&self.perch).unwrap() });
        self.g.target = Some(self.home());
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
        // Only the pranks switched back on get her away from home.
        let home = w.home();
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
    if w.quiet() && w.home().distance(w.g.at) < 4. {
        // From there all of them look at the middle of the screen. The picture Sir Booh stands in looks to the left as it is.
        w.g.dir = if w.is_booh() { w.near_side() } else { -w.near_side() };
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
        if w.quiet() {
            w.clear_away();
            w.g.target = (!w.open).then(|| w.home());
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

    use kurbo::Rect;
    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{goose, middle, settings, until};
    use crate::shell::{Effect, Input, Look};
    use crate::stage::{Depth, Kind};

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

    const HELPERS: [&str; 3] = ["goose", "booh", "raccoon"];

    fn at(goose: &Goose) -> Point {
        goose.play.with(|w| w.g.at)
    }

    /// Carries her there, as far as the screen goes, and lets her stand around for a while.
    fn drop_at(goose: &mut Goose, to: Point) -> Vec<Effect> {
        let from = middle(goose);
        let way = to - at(goose);
        goose.input(Input::Press(from));
        goose.input(Input::Pointer(from + way, Look::Arrow));
        goose.input(Input::Release(from + way));
        (0..2000).flat_map(|_| goose.step(16.)).collect()
    }

    fn kept_places(effects: &[Effect]) -> Vec<&str> {
        effects
            .iter()
            .filter_map(|e| if let Effect::Keep { key: "goose-place", value } = e { Some(value.as_str()) } else { None })
            .collect()
    }

    #[test]
    fn in_quiet_mode_she_stays_where_she_was_put() {
        for helper in HELPERS {
            let mut goose = goose(json!({ "helper": helper, "mode": "quiet" }));
            let place = Point::new(300., 420.);
            drop_at(&mut goose, place);
            assert!(at(&goose).distance(place) < 2., "{helper}: {}", at(&goose));
            goose.input(Input::Menu(crate::shell::MenuAct::Ask));
            goose.input(Input::Escape);
            assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.arrived)));
            assert!(at(&goose).distance(place) < 2., "{helper}: {}", at(&goose));
        }
    }

    #[test]
    fn she_goes_back_to_her_place_after_a_restart() {
        let mut first = goose(json!({ "mode": "quiet" }));
        let effects = drop_at(&mut first, Point::new(700., 80.));
        let value = kept_places(&effects).last().expect("a place to keep").to_string();
        let mut second = crate::goose::tests::goose_with(json!({ "mode": "quiet" }), [("goose-place".into(), value)].into());
        assert!(until(&mut second, |goose, _| at(goose).distance(Point::new(700., 80.)) < 2.));
    }

    #[test]
    fn near_the_corner_she_forgets_her_place() {
        let mut goose = goose(json!({ "mode": "quiet" }));
        let corner = goose.play.with(|w| w.corner());
        drop_at(&mut goose, Point::new(300., 420.));
        let effects = drop_at(&mut goose, corner - Vec2::new(60., 40.));
        assert_eq!(kept_places(&effects), ["null"]);
        assert!(at(&goose).distance(corner) < 2.);
        drop_at(&mut goose, Point::new(300., 420.));
        drop_at(&mut goose, Point::new(5000., 5000.));
        assert!(at(&goose).distance(corner) < 2.);
    }

    #[test]
    fn outside_quiet_mode_she_keeps_no_place() {
        let mut goose = goose(json!({ "mode": "normal" }));
        assert!(kept_places(&drop_at(&mut goose, Point::new(300., 420.))).is_empty());
        assert!(at(&goose).distance(Point::new(300., 420.)) > 2.);
    }

    #[test]
    fn a_click_does_not_make_a_place_of_where_she_walks() {
        let mut goose = goose(json!({ "mode": "quiet" }));
        for _ in 0..2 {
            let at = middle(&goose);
            crate::goose::tests::click(&mut goose, at);
            assert!(kept_places(&goose.step(16.)).is_empty());
        }
    }

    #[test]
    fn her_place_keeps_its_distance_to_the_edges_of_another_screen() {
        let sizes = [Size::new(1280., 720.), Size::new(3840., 2160.), Size::new(400., 300.), Size::new(1920., 1080.)];
        for (right, low) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut goose = goose(json!({ "mode": "quiet" }));
            let frame = goose.play.with(|w| w.frame());
            let place = |screen: Size| {
                let x = if right { screen.width - frame.width - 20. } else { 20. };
                Point::new(x, if low { screen.height - frame.height - 100. } else { 100. })
            };
            // The one in the lower right is too near to the corner to count.
            let up = Vec2::new(0., if right && low { 90. } else { 0. });
            drop_at(&mut goose, place(Size::new(1920., 1080.)) - up);
            for size in sizes {
                goose.input(Input::Resize(size));
                let (x, y) = (place(size).x, held(place(size).y - up.y, 0., size.height - frame.height));
                let middle = (size.height - frame.height) / 2.;
                let y = if low { y.max(middle) } else { y.min(middle) };
                assert!(at(&goose).distance(Point::new(x, y)) < 2., "{right} {low} {size}: {}", at(&goose));
            }
        }
    }

    #[test]
    fn a_place_far_from_every_edge_stays_on_a_smaller_screen() {
        let mut goose = goose(json!({ "mode": "quiet" }));
        drop_at(&mut goose, Point::new(860., 450.));
        goose.input(Input::Resize(Size::new(1024., 600.)));
        assert!(at(&goose).distance(Point::new(443., 225.)) < 2., "{}", at(&goose));
    }

    #[test]
    fn from_every_place_they_look_at_the_middle_and_their_bubble_fits() {
        let screen = Size::new(1920., 1080.);
        for helper in HELPERS {
            for (x, y) in [(0., 0.), (0., 500.), (0., 1080.), (800., 0.), (1000., 1080.), (1920., 0.), (1920., 500.)] {
                let mut goose = goose(json!({ "helper": helper, "mode": "quiet" }));
                drop_at(&mut goose, Point::new(x, y));
                let right = goose.play.with(|w| w.middle() > screen.width / 2.);
                // The picture Sir Booh stands in looks to the left as it is.
                let dir = if right == (helper == "booh") { 1. } else { -1. };
                assert_eq!(goose.play.with(|w| w.g.dir), dir, "{helper} at {x}, {y}");
                goose.input(Input::Poke("remind".into()));
                goose.step(16.);
                let (bubble, frame) = goose.play.with(|w| {
                    let size = w.bubble.as_ref().unwrap().size;
                    let at = crate::bubble::seat(w.size, &w.speaker(), size).at;
                    (Rect::from_origin_size(at, size), Rect::from_origin_size(w.g.at, w.frame()))
                });
                assert_eq!(screen.to_rect().intersect(bubble), bubble, "{helper} at {x}, {y}");
                assert_eq!(bubble.intersect(frame).area(), 0., "{helper} at {x}, {y}");
            }
        }
    }

    #[test]
    fn with_the_change_to_quiet_mode_she_tidies_up_without_a_sound() {
        let litter = |goose: &Goose| {
            goose.play.with(|w| {
                let note = pranks::scraps::note(w);
                w.stage.put(note, Depth::Behind, w.now)
            })
        };
        let papers = |goose: &Goose| goose.play.with(|w| w.stage.count(Kind::Scrap));
        let mut goose = goose(json!({ "mode": "normal" }));
        litter(&goose);
        goose.input(Input::Settings(Box::new(settings(json!({ "volume": 20 })))));
        assert_eq!(papers(&goose), 1);
        goose.step(16.);
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "quiet" })))));
        assert_eq!(papers(&goose), 0);
        assert!(!crate::goose::tests::clips(&goose.step(16.)).contains(&"paper"));
        litter(&goose);
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "quiet", "volume": 30 })))));
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "normal" })))));
        assert_eq!(papers(&goose), 1);
    }
}
