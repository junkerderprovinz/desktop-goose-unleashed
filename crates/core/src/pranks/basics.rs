//! The everyday mischief: eggs, mud, sticks, stolen pointers and shoved windows.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, Point, Rect, Size, Vec2};

use super::scraps;
use crate::art::{ARROW, EGG, HAND, IBEAM, STICK, footprint};
use crate::canvas::{Canvas, Group};
use crate::figure::{Act, MUD, SNAP_MS, stick_end};
use crate::mind::{Peek, held};
use crate::motion::{bezier, ease_out, mix, part};
use crate::raccoon;
use crate::script::next_frame;
use crate::settings::Helper;
use crate::shell::{Effect, Look, WindowInFront};
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Play, World};

pub(crate) fn peck(play: &Play) {
    play.with(|w| {
        let (ms, sound) = match w.who {
            Some(Helper::Booh) => (1600., Some("whoosh")),
            Some(Helper::Raccoon) => (2600., Some("wash")),
            _ => (1300., None),
        };
        w.act(Act::Peck, Some(ms));
        w.g.pause = w.g.pause.max(ms);
        if let Some(sound) = sound {
            w.sound(sound);
        }
    });
}

/// Off the screen for a while, then only the head comes back for a look.
pub(crate) fn peek(play: &Play) {
    play.perform(|play| async move {
        let side = play.with(|w| w.near_side());
        let away = play.with(|w| w.beyond(side));
        play.walk_to(away).await;
        let _back = play.at_the_end(|play| play.with(World::step_in));
        let (hidden, seen) = play.with(|w| look_in(w, side));
        let wait = play.with(|w| w.between(700., 3200.));
        play.wait(wait).await;
        play.walk_to(seen).await;
        play.with(|w| {
            w.act(Act::Honk, Some(2600.));
            let line = w.deal_text("peeks");
            w.shout(line, 2400.);
            w.sound("ask");
        });
        play.wait(2700.).await;
        play.walk_to(hidden).await;
        let way = play.with(|w| {
            w.errand.as_mut().unwrap().peek = None;
            w.g.at = w.beyond(side);
            w.way_back_in(side)
        });
        play.walk_to(way).await;
    });
}

impl World {
    /// Puts her back onto the screen, at the edge she is beyond.
    pub(super) fn step_in(&mut self) {
        self.g.at.x = held(self.g.at.x, 0., self.size.width - self.width());
        self.g.at.y = held(self.g.at.y, 0., self.size.height - self.height() - 40.);
    }
}

// Where she waits out of sight, and how far she leans in from there.
fn look_in(w: &mut World, side: f64) -> (Point, Point) {
    let below = w.chance(0.4);
    // How much of each shows below and at either side.
    let (low, left, right) = match w.who {
        Some(Helper::Booh) => (72., -42., 38.),
        Some(Helper::Raccoon) => (70., -34., 72.),
        _ => (64., -92., 24.),
    };
    let (hidden, seen) = if below {
        let x = w.size.width * w.between(0.2, 0.8);
        (Point::new(x, w.size.height + 12.), Point::new(x, w.size.height - low))
    } else {
        let y = held(w.g.at.y, 120., w.size.height - w.height() - 60.);
        (Point::new(w.beyond(side).x, y), Point::new(if side < 0. { left } else { w.size.width - right }, y))
    };
    w.errand.as_mut().unwrap().peek = Some(if below { Peek::Below } else { Peek::Side });
    w.g.at = hidden;
    let any = if w.rng.bool() { 1. } else { -1. };
    w.g.dir = if below { any } else { -side };
    (hidden, seen)
}

pub(crate) fn mud(play: &Play) {
    play.perform(|play| async move {
        let side = play.with(|w| w.near_side());
        let away = play.with(|w| w.beyond(side));
        play.walk_to(away).await;
        let back = play.with(|w| {
            w.g.mud = MUD;
            w.sound("mud");
            w.way_back_in(side)
        });
        play.walk_to(back).await;
    });
}

impl World {
    /// Leaves a print where a foot comes down in this picture of the walk.
    pub(crate) fn leave_print(&mut self, col: u32) {
        let (x, y) = match col {
            1 => (63., 143.),
            4 => (71., 136.),
            _ => return,
        };
        /// The ground is seen at an angle, so prints are flatter than they are long.
        const FLAT: f64 = 0.34;
        const DRY_MS: f64 = 16_000.;
        let wet = self.g.mud / MUD;
        self.g.mud -= 1.;
        let (down, along) = self.g.heading.sin_cos();
        let turn = (down / FLAT).atan2(along) + FRAC_PI_2;
        let splashes: Vec<_> = (0..3).map(|_| (self.between(2., 34.), self.between(20., 36.), self.between(0.6, 1.6))).collect();
        let look = move |_: &Node, _: &World, c: &mut dyn Canvas| {
            let middle = Vec2::new(15., 15.);
            c.begin(Group::Move(
                Affine::translate(middle) * Affine::scale_non_uniform(1., FLAT) * Affine::rotate(turn) * Affine::translate(-middle),
            ));
            footprint(wet, &splashes, c);
            c.end();
        };
        let mut print = Node::new(Kind::Print, Size::new(30., 30.), look).placed(self.across(x) - 15., self.g.at.y + y - 15.);
        print.alpha = 0.4 + 0.55 * wet;
        print.fades = Some((self.now + 0.6 * DRY_MS, 0.4 * DRY_MS));
        self.stage.put(print, Depth::Ground, self.now);
    }
}

pub(crate) fn egg(play: &Play) {
    if play.with(|w| w.stage.count(Kind::Egg) > 1) {
        return;
    }
    play.perform(|play| async move {
        play.act(Act::Lay, Some(1100.));
        play.wait(1100.).await;
        let look = |node: &Node, w: &World, c: &mut dyn Canvas| node.pop(w, c, |c| EGG.paint(node.size.to_rect(), c));
        let at = play.with(|w| {
            w.sound("egg");
            let x = w.art_left() + w.width() * if w.g.dir > 0. { 0.08 } else { 0.6 };
            Point::new(x, w.g.at.y + w.height() - 36.)
        });
        let mut egg = Node::new(Kind::Egg, Size::new(27., 34.), look).placed(at.x, at.y).litter();
        egg.tap = Some(std::rc::Rc::new(|_, _| {}));
        let id = play.put(egg, Depth::Behind);
        play.node(id, |egg| {
            egg.tap = Some(std::rc::Rc::new(move |play, _| {
                play.with(|w| {
                    w.stage.remove(id);
                    if w.silent() {
                        let line = w.text("touchedEgg");
                        w.shout(line, 2400.);
                    }
                });
            }));
        });
    });
}

fn stick(_: &mut World) -> Node {
    Node::new(Kind::Stick, Size::new(120., 34.), |node, _, c| STICK.paint(node.size.to_rect(), c)).litter()
}

pub(crate) fn fetch_stick(play: &Play) {
    if play.with(|w| w.stage.find(Kind::Stick).is_some()) {
        return throw_stick(play);
    }
    scraps::fetch(play, true, stick);
}

/// The stick flies, she runs after it and brings it back to the pointer.
pub(crate) fn throw_stick(play: &Play) {
    play.perform(|play| async move {
        let (id, from, to) = play.with(|w| {
            let id = w.stage.find(Kind::Stick).unwrap_or_else(|| {
                let node = stick(w);
                w.stage.put(node, Depth::Behind, w.now)
            });
            w.hold(id);
            let from = w.stage.get(id).map_or(w.g.at, |n| n.at);
            (id, from, w.random_spot() + Vec2::new(0., 60.))
        });
        let down = play.at_the_end(move |play| play.with(|w| w.put_down(id)));
        let start = play.now();
        loop {
            let k = part(play.now() - start, 750.);
            let there = play.node(id, |n| {
                n.at = Point::new(mix(from.x, to.x, ease_out(k)), mix(from.y, to.y, bezier(0.3, -0.6, 0.7, 1., k)));
                n.turn = 720. * k;
            });
            if k >= 1. || there.is_none() {
                break;
            }
            next_frame().await;
        }
        drop(down);
        bring(&play, id).await;
    });
}

/// She runs for a stick somebody moved.
pub(crate) fn run_for(play: &Play, id: Id) {
    play.perform(move |play| async move { bring(&play, id).await });
}

/// Walks her up to a thing, wherever somebody carries it in the meantime. Says whether it is still there.
pub(super) async fn catch_up(play: &Play, id: Id, beside: fn(&World, Id) -> Option<Point>) -> bool {
    loop {
        let Some(spot) = play.with(|w| beside(w, id)) else { return false };
        let there = play.with(|w| {
            let there = w.g.at.distance(spot) < 2. && !w.holds(id);
            w.g.target = (!there).then_some(spot);
            there
        });
        if there {
            return true;
        }
        next_frame().await;
    }
}

fn beside_the_stick(w: &World, id: Id) -> Option<Point> {
    let node = w.stage.get(id)?;
    let dir = if node.bounds().center().x > w.middle() { 1. } else { -1. };
    let low = w.reach_low();
    let x = node.at.x + stick_end(dir) - w.ahead(low, dir);
    let y = node.at.y + 21. - low.y;
    Some(Point::new(held(x, -w.width() / 2., w.size.width - w.width() / 2.), held(y, -60., w.size.height - w.height())))
}

async fn bring(play: &Play, id: Id) {
    let _down = loop {
        if !catch_up(play, id, beside_the_stick).await {
            return;
        }
        if let Some(down) = grab(play, id).await {
            break down;
        }
    };
    let to = play.with(|w| {
        let at = w.pointer - Vec2::new(w.width(), w.height() / 2.);
        Point::new(held(at.x, 20., w.size.width - w.width() - 20.), held(at.y, 60., w.size.height - w.height() - 60.))
    });
    play.walk_to(to).await;
    drop(_down);
    scraps::let_go(play, id);
}

// She bends down, closes her beak on something and comes up with it, unless somebody was faster. It falls when the
// guard goes.
async fn grab(play: &Play, id: Id) -> Option<impl Drop + use<>> {
    play.with(|w| {
        if let Some(node) = w.stage.get(id) {
            w.face(node.bounds().center().x);
        }
        w.act(Act::Reach, Some(520.));
    });
    play.wait(SNAP_MS).await;
    if play.with(|w| w.holds(id)) {
        return None;
    }
    play.with(|w| {
        if w.is_booh() {
            w.sound_at("whoosh", 0.5);
        }
        w.take(id);
    });
    let down = play.at_the_end(move |play| play.with(|w| w.put_down(id)));
    play.wait(280.).await;
    Some(down)
}

/// How far she runs after the pointer on a screen of the usual size.
const HUNT: f64 = 1920.;
const USUAL: Size = Size::new(1920., 1080.);
/// How long she keeps the pointer before she gives up on the ransom.
const RANSOM_MS: f64 = 9000.;

/// She hunts the pointer, carries it off in her beak and lets go further away. As a hostage she keeps it
/// and leaves a note.
pub(crate) fn steal_pointer(play: &Play, hostage: bool) {
    play.perform(move |play| async move {
        play.errand(|e| e.chasing = true);
        if !hunt(&play).await {
            return;
        }
        play.errand(|e| e.chasing = false);
        play.with(|w| w.face(w.pointer.x));
        play.act(Act::Snap, Some(520.));
        play.wait(SNAP_MS).await;
        let prey = play.with(|w| {
            w.sound("snap");
            // The real one is hidden as long as she has it.
            let node = drawn_pointer(w.look);
            let prey = w.stage.put(node, Depth::Before, w.now);
            w.take(prey);
            w.errand.as_mut().unwrap().pointer = true;
            prey
        });
        let back = play.at_the_end(move |play| {
            play.with(|w| {
                w.stage.remove(prey);
                if let Some(errand) = &mut w.errand {
                    (errand.pointer, errand.held) = (false, None);
                }
            });
        });
        play.wait(280.).await;
        let away = play.with(|w| {
            let side = if w.g.at.x < w.size.width / 2. { 1. } else { -1. };
            w.way_back_in(side)
        });
        play.walk_to(away).await;
        if hostage {
            return ransom(&play).await;
        }
        if play.with(|w| w.who == Some(Helper::Raccoon)) {
            gloat(&play, prey).await;
        }
        drop(back);
        play.with(|w| {
            let line = w.text("gotPointer");
            w.shout(line, 1800.);
        });
    });
}

// He looks at his loot from all sides, then hides it behind his back and has seen nothing.
async fn gloat(play: &Play, loot: Id) {
    play.errand(|e| e.posture = Some(raccoon::INSPECTING));
    play.wait(1300.).await;
    for _ in 0..2 {
        for (face, ms) in [("shout", 170.), ("grin", 230.)] {
            play.errand(|e| e.posture = Some(raccoon::biting(face)));
            play.wait(ms).await;
        }
        play.with(|w| w.sound_at("peck", 0.6));
    }
    play.with(|w| w.stage.shift(loot, Depth::Behind));
    play.errand(|e| e.posture = Some(raccoon::INNOCENT));
    play.wait(1900.).await;
    play.errand(|e| e.posture = None);
}

async fn ransom(play: &Play) {
    let note = play.with(|w| {
        let x = w.g.at.x + if w.g.dir > 0. { w.width() + 10. } else { -250. };
        let at = (held(x, 10., w.size.width - 260.), held(w.g.at.y + 10., 40., w.size.height - 200.));
        w.sound("paper");
        let mut node = scraps::ransom(w).placed(at.0, at.1);
        node.tap = Some(std::rc::Rc::new(|play, _| play.drop_everything()));
        w.stage.put(node, Depth::Behind, w.now)
    });
    let _free = play.at_the_end(move |play| {
        play.remove(note);
        play.say("hostages", 2200.);
    });
    play.wait(RANSOM_MS).await;
}

// Says whether she caught it.
async fn hunt(play: &Play) -> bool {
    let far = |size: Size| size.to_vec2().hypot();
    let until = play.with(|w| w.now + HUNT / w.speed() * 1000. * (far(w.size) / far(USUAL)).max(1.));
    let mut detour = Some(play.with(detour));
    play.with(|w| w.g.arrived = false);
    loop {
        let (caught, over) = play.with(|w| {
            if detour.is_some_and(|via| via.distance(w.g.at) <= 30.) {
                detour = None;
            }
            // Reaching the detour is not reaching the pointer.
            let caught = std::mem::take(&mut w.g.arrived) && detour.is_none();
            w.g.target = Some(detour.unwrap_or_else(|| under_the_beak(w)));
            (caught, w.now > until)
        });
        if caught || over {
            play.with(|w| w.g.target = None);
            return caught;
        }
        next_frame().await;
    }
}

fn under_the_beak(w: &World) -> Point {
    let reach = w.reach();
    let ahead = w.ahead(reach, w.pointer.x - w.middle());
    let x = held(w.pointer.x - ahead, -w.width() / 2., w.size.width - w.width() / 2.);
    Point::new(x, held(w.pointer.y - reach.y, -60., w.size.height - w.height()))
}

// A sneaky way round to the pointer, different every time.
fn detour(w: &mut World) -> Point {
    let goal = w.pointer - Vec2::new(w.width(), w.height()) / 2.;
    let turn = if w.rng.bool() { FRAC_PI_2 } else { -FRAC_PI_2 };
    let away = Vec2::from_angle((w.pointer - w.g.at).atan2() + turn) * w.between(120., 340.);
    let at = w.g.at.midpoint(goal) + away;
    Point::new(held(at.x, 0., w.size.width - w.width()), held(at.y, 0., w.size.height - w.height() - 40.))
}

fn drawn_pointer(look: Look) -> Node {
    let (drawing, width) = match look {
        Look::Arrow => (&ARROW, 20.),
        Look::Hand => (&HAND, 24.),
        Look::Beam => (&IBEAM, 12.),
    };
    Node::new(Kind::Pointer, Size::new(width, 28.), move |node, _, c| drawing.paint(node.size.to_rect(), c))
}

/// She leans against the window in front and shoves it aside.
pub(crate) fn push_window(play: &Play) {
    play.perform(|play| async move {
        let here = |window: &WindowInFront| play.with(|w| w.size.to_rect().contains(window.place.center()));
        let Some(window) = play.front().await.filter(here) else { return };
        let Rect { x0, x1, .. } = window.place;
        let Some((start, dir)) = play.with(|w| {
            let dir = if window.place.center().x < w.size.width / 2. { 1. } else { -1. };
            // With her neck stretched out the beak reaches the far end of her frame and rests on the edge.
            let x = match w.who {
                Some(Helper::Raccoon) => (if dir > 0. { x0 } else { x1 }) - w.ahead(raccoon::PUSH, dir),
                _ if dir > 0. => x0 - w.width() + 4.,
                _ => x1 - 4.,
            };
            let y = held(window.place.center().y - w.height() / 2., 20., w.size.height - w.height() - 60.);
            (x >= -w.width() && x <= w.size.width).then_some((Point::new(x, y), dir))
        }) else {
            return;
        };
        play.walk_to(start).await;
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.shoving, errand.drags) = (true, Some("drag-window"));
            w.g.target = Some(w.g.at + Vec2::new(dir * 190., 0.));
            w.g.arrived = false;
        });
        while !play.with(|w| w.g.arrived) {
            next_frame().await;
            play.with(|w| w.effects.push(Effect::MoveWindow { id: window.id, x: x0 + w.g.at.x - start.x }));
        }
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.shoving, errand.drags) = (false, None);
            w.honk();
        });
    });
}

pub(crate) fn tidy_up(play: &Play) {
    play.with(|w| {
        w.clear_away();
        w.sound("paper");
    });
}

impl World {
    pub(crate) fn clear_away(&mut self) {
        self.around().into_iter().for_each(|id| self.stage.remove(id));
    }

    /// Whatever lies around, except for what she carries.
    pub(crate) fn around(&self) -> Vec<Id> {
        let held = self.errand.as_ref().and_then(|e| e.held);
        let lies = |n: &&Node| (n.cross.is_some() || matches!(n.kind, Kind::Can | Kind::Drawing | Kind::Print)) && held != Some(n.id);
        self.stage.iter().filter(lies).map(|n| n.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{goose, until};
    use crate::shell::{Input, MenuAct};

    fn held(goose: &Goose) -> Option<Kind> {
        goose.play.with(|w| w.stage.get(w.errand.as_ref()?.held?).map(|n| n.kind))
    }

    fn count(goose: &Goose, kind: Kind) -> usize {
        goose.play.with(|w| w.stage.count(kind))
    }

    /// Five papers lie around, the most she brings on her own. Returns the oldest.
    fn littered() -> (Goose, Id) {
        let goose = goose(json!({}));
        let ids = [0; 5].map(|_| {
            goose.play.with(|w| {
                let note = scraps::note(w);
                w.stage.put(note, Depth::Behind, w.now)
            })
        });
        (goose, ids[0])
    }

    #[test]
    fn the_oldest_paper_makes_room_for_one_somebody_asked_for() {
        for ask in [Input::Poke("prank:note".into()), Input::Poke("prank:photo".into()), Input::Menu(MenuAct::Meme)] {
            let (mut goose, oldest) = littered();
            goose.input(ask);
            assert!(until(&mut goose, |goose, _| count(goose, Kind::Scrap) == 5));
            assert!(goose.play.with(|w| w.stage.get(oldest).is_none()));
        }
    }

    #[test]
    fn of_her_own_accord_she_brings_no_sixth_paper_but_her_toys() {
        for (id, kind) in [("note", None), ("duck", Some(Kind::Duck)), ("fetch", Some(Kind::Stick))] {
            let (mut goose, _) = littered();
            crate::pranks::start(&goose.play, id);
            let mut brought = None;
            until(&mut goose, |goose, _| {
                brought = held(goose);
                brought.is_some() || goose.play.with(|w| w.errand.is_none())
            });
            assert_eq!(brought, kind, "{id}");
        }
    }

    #[test]
    fn she_fetches_the_stick_that_lies_there() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| {
            let stick = stick(w).placed(1200., 600.);
            w.stage.put(stick, Depth::Behind, w.now)
        });
        goose.input(Input::Poke("prank:fetch".into()));
        assert!(until(&mut goose, |goose, _| held(goose) == Some(Kind::Stick)));
        assert_eq!(count(&goose, Kind::Stick), 1);
    }

    #[test]
    fn she_has_only_one_duck() {
        let mut goose = goose(json!({}));
        for _ in 0..2 {
            goose.input(Input::Poke("prank:duck".into()));
            goose.step(16.);
            assert!(goose.play.with(|w| w.errand.is_some()));
            assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.errand.is_none())));
            assert_eq!(count(&goose, Kind::Duck), 1);
            assert!(goose.play.with(|w| w.bubble.is_some()));
        }
    }

    #[test]
    fn the_pointer_she_took_is_in_her_beak() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("prank:mouse".into()));
        assert!(until(&mut goose, |goose, _| goose.robbed()));
        assert_eq!(held(&goose), Some(Kind::Pointer));
        assert!(until(&mut goose, |goose, _| !goose.robbed()));
        assert_eq!(count(&goose, Kind::Pointer), 0);
    }

    #[test]
    fn she_gets_a_pointer_at_the_far_end_of_a_large_screen() {
        for seed in 0..10 {
            let mut goose = goose(json!({}));
            goose.input(Input::Resize(Size::new(3840., 2160.)));
            goose.input(Input::Pointer(Point::new(3700., 300.), Look::Arrow));
            goose.play.with(|w| w.rng.seed(seed));
            goose.input(Input::Poke("prank:mouse".into()));
            until(&mut goose, |goose, _| goose.robbed() || goose.play.with(|w| w.errand.is_none()));
            assert!(goose.robbed(), "{seed}");
        }
    }

    #[test]
    fn in_quiet_mode_she_gets_from_her_corner_to_the_pointer() {
        for seed in 0..10 {
            let mut goose = goose(json!({ "mode": "quiet" }));
            goose.input(Input::Pointer(Point::new(400., 300.), Look::Arrow));
            goose.play.with(|w| {
                w.g.at = w.home();
                w.rng.seed(seed);
            });
            goose.input(Input::Poke("prank:mouse".into()));
            until(&mut goose, |goose, _| goose.robbed() || goose.play.with(|w| w.errand.is_none()));
            assert!(goose.robbed(), "{seed}");
        }
    }

    #[test]
    fn she_looks_at_the_pointer_she_snaps_at() {
        for helper in ["goose", "raccoon"] {
            for seed in 0..20 {
                let mut goose = goose(json!({ "helper": helper }));
                let pointer = Point::new(1012., 560.);
                goose.input(Input::Pointer(pointer, Look::Arrow));
                goose.play.with(|w| {
                    w.g.at = Point::new(900., 500.);
                    w.rng.seed(seed);
                });
                goose.input(Input::Poke("prank:mouse".into()));
                assert!(until(&mut goose, |goose, _| goose.robbed()));
                let off = goose.play.with(|w| w.beak()).distance(pointer);
                assert!(off < 60., "{helper} {seed}: {off}");
            }
        }
    }

    /// A stick on the ground that she runs for.
    fn stick_to_fetch(at: Point) -> (Goose, Id) {
        let goose = goose(json!({}));
        let id = goose.play.with(|w| {
            let stick = stick(w).placed(at.x, at.y);
            w.stage.put(stick, Depth::Behind, w.now)
        });
        run_for(&goose.play, id);
        (goose, id)
    }

    fn middle_of(goose: &Goose, id: Id) -> Point {
        goose.play.node(id, |n| n.bounds().center()).unwrap()
    }

    #[test]
    fn she_follows_a_stick_that_is_carried_away_and_takes_it_where_it_is_dropped() {
        let (mut goose, id) = stick_to_fetch(Point::new(700., 600.));
        goose.step(16.);
        let to = Point::new(1200., 400.);
        let at = middle_of(&goose, id);
        goose.input(Input::Press(at));
        goose.input(Input::Pointer(to, Look::Arrow));
        for _ in 0..1500 {
            goose.step(16.);
            assert_eq!(held(&goose), None);
        }
        goose.input(Input::Release(to));
        let mut lay = to;
        assert!(until(&mut goose, |goose, _| {
            let taken = held(goose).is_some();
            if !taken {
                lay = middle_of(goose, id);
            }
            taken
        }));
        assert_eq!(lay, to);
        assert!(goose.play.with(|w| w.beak()).distance(lay) < 80.);
    }

    #[test]
    fn a_stick_can_be_snatched_away_from_under_her_beak() {
        let (mut goose, id) = stick_to_fetch(Point::new(500., 900.));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.act == Act::Reach)));
        let at = middle_of(&goose, id);
        goose.input(Input::Press(at));
        for _ in 0..60 {
            goose.step(16.);
            assert_eq!(held(&goose), None);
        }
        goose.input(Input::Release(at));
        assert!(until(&mut goose, |goose, _| held(goose) == Some(Kind::Stick)));
    }

    #[test]
    fn a_window_on_the_screen_above_is_not_hers_to_push() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("prank:windows".into()));
        while !goose.step(16.).contains(&Effect::AskFront) {}
        goose.input(Input::Front(Some(WindowInFront { id: 7, place: Rect::new(400., -900., 1200., -300.) })));
        assert!(until(&mut goose, |goose, effects| {
            assert!(!effects.iter().any(|e| matches!(e, Effect::MoveWindow { .. })));
            goose.play.with(|w| w.errand.is_none())
        }));
    }

    #[test]
    fn a_prank_without_paper_costs_none() {
        let (mut goose, oldest) = littered();
        goose.input(Input::Poke("prank:nap".into()));
        assert!(goose.play.with(|w| w.stage.get(oldest).is_some()));
    }
}
