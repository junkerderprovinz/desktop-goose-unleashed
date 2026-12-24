//! The everyday mischief: eggs, mud, sticks, stolen pointers and shoved windows.

use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, Point, Rect, Size, Vec2};

use super::scraps;
use crate::art::{ARROW, EGG, HAND, IBEAM, STICK, footprint};
use crate::canvas::{Canvas, Group};
use crate::figure::{Act, MUD, REACH, SNAP_MS, TO_THE_GROUND, stick_end};
use crate::mind::{Peek, held};
use crate::motion::{bezier, ease_out, mix, part};
use crate::script::next_frame;
use crate::shell::{Effect, Look};
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Play, World};

pub(crate) fn peck(play: &Play) {
    play.with(|w| {
        let ms = if w.is_goose() { 1300. } else { 1600. };
        w.act(Act::Peck, Some(ms));
        w.g.pause = w.g.pause.max(ms);
        if !w.is_goose() {
            w.sound("whoosh");
        }
    });
}

/// Off the screen for a while, then only the head comes back for a look.
pub(crate) fn peek(play: &Play) {
    play.perform(|play| async move {
        let side = play.with(|w| w.near_side());
        let away = play.with(|w| w.beyond(side));
        play.walk_to(away).await;
        let _back = play.at_the_end(|play| {
            play.with(|w| {
                w.g.at.x = held(w.g.at.x, 0., w.size.width - w.width());
                w.g.at.y = held(w.g.at.y, 0., w.size.height - w.height() - 40.);
            });
        });
        let (hidden, seen) = play.with(|w| look_in(w, side));
        let wait = play.with(|w| w.between(700., 3200.));
        play.wait(wait).await;
        play.walk_to(seen).await;
        play.with(|w| {
            w.act(Act::Honk, Some(2600.));
            let line = w.deal_text(if w.is_goose() { "peeks" } else { "peeksBooh" });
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

// Where she waits out of sight, and how far she leans in from there.
fn look_in(w: &mut World, side: f64) -> (Point, Point) {
    let below = w.chance(0.4);
    let goose = w.is_goose();
    let (hidden, seen) = if below {
        let x = w.size.width * w.between(0.2, 0.8);
        (Point::new(x, w.size.height + 12.), Point::new(x, w.size.height - if goose { 64. } else { 72. }))
    } else {
        let y = held(w.g.at.y, 120., w.size.height - w.height() - 60.);
        let (left, right) = if goose { (-92., 24.) } else { (-42., 38.) };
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
    if play.with(|w| w.stage.find(Kind::Stick).is_none()) {
        scraps::fetch(play, false, stick);
    }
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

async fn bring(play: &Play, id: Id) {
    let Some(spot) = play.with(|w| {
        let node = w.stage.get(id)?;
        w.g.dir = if node.bounds().center().x > w.middle() { 1. } else { -1. };
        let x = node.at.x + stick_end(w.g.dir);
        let x = if w.g.dir > 0. { x - REACH.x } else { x + REACH.x - w.width() * 0.84 };
        let y = node.at.y + 21. - REACH.y - TO_THE_GROUND;
        Some(Point::new(held(x, -w.width() / 2., w.size.width - w.width() / 2.), held(y, -60., w.size.height - w.height())))
    }) else {
        return;
    };
    play.walk_to(spot).await;
    let _down = grab(play, Act::Reach, id).await;
    let to = play.with(|w| {
        let at = w.pointer - Vec2::new(w.width(), w.height() / 2.);
        Point::new(held(at.x, 20., w.size.width - w.width() - 20.), held(at.y, 60., w.size.height - w.height() - 60.))
    });
    play.walk_to(to).await;
    drop(_down);
    scraps::let_go(play, id);
}

// She bends down, closes her beak on something and comes up with it. It falls when the guard goes.
async fn grab(play: &Play, act: Act, id: Id) -> impl Drop + use<> {
    play.act(act, Some(520.));
    play.wait(SNAP_MS).await;
    play.with(|w| {
        if !w.is_goose() {
            w.sound_at("whoosh", 0.5);
        }
        w.take(id);
    });
    let down = play.at_the_end(move |play| play.with(|w| w.put_down(id)));
    play.wait(280.).await;
    down
}

const HUNT_MS: f64 = 6000.;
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
        play.act(Act::Snap, Some(520.));
        play.wait(SNAP_MS).await;
        let prey = play.with(|w| {
            w.sound("snap");
            let prey = (!w.real_pointer).then(|| {
                let node = drawn_pointer(w.look);
                w.stage.put(node, Depth::Before, w.now)
            });
            if let Some(id) = prey {
                w.take(id);
            }
            w.errand.as_mut().unwrap().pointer = true;
            prey
        });
        let back = play.at_the_end(move |play| {
            play.with(|w| {
                if let Some(id) = prey {
                    w.stage.remove(id);
                }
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
        drop(back);
        play.with(|w| {
            let line = w.text("gotPointer");
            w.shout(line, 1800.);
        });
    });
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
    let until = play.now() + HUNT_MS;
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
    let ahead = if w.pointer.x > w.middle() { REACH.x } else { w.width() * 0.84 - REACH.x };
    let x = held(w.pointer.x - ahead, -w.width() / 2., w.size.width - w.width() / 2.);
    Point::new(x, held(w.pointer.y - REACH.y, -60., w.size.height - w.height()))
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
        let Some(window) = play.front().await else { return };
        let Rect { x0, x1, .. } = window.place;
        let Some((start, dir)) = play.with(|w| {
            let dir = if window.place.center().x < w.size.width / 2. { 1. } else { -1. };
            // With her neck stretched out the beak reaches the far end of her frame and rests on the edge.
            let x = if dir > 0. { x0 - w.width() + 4. } else { x1 - 4. };
            let y = held(window.place.center().y - w.height() / 2., 20., w.size.height - w.height() - 60.);
            (x >= -w.width() && x <= w.size.width).then_some((Point::new(x, y), dir))
        }) else {
            return;
        };
        play.walk_to(start).await;
        play.with(|w| {
            w.sound("scrape");
            w.errand.as_mut().unwrap().shoving = true;
            w.g.target = Some(w.g.at + Vec2::new(dir * 190., 0.));
            w.g.arrived = false;
        });
        while !play.with(|w| w.g.arrived) {
            next_frame().await;
            play.with(|w| w.effects.push(Effect::MoveWindow { id: window.id, x: x0 + w.g.at.x - start.x }));
        }
        play.with(|w| {
            w.errand.as_mut().unwrap().shoving = false;
            w.honk();
        });
    });
}

pub(crate) fn tidy_up(play: &Play) {
    play.with(|w| {
        w.around().into_iter().for_each(|id| w.stage.remove(id));
        w.sound("paper");
    });
}

impl World {
    /// Whatever lies around, except for what she carries.
    pub(crate) fn around(&self) -> Vec<Id> {
        let held = self.errand.as_ref().and_then(|e| e.held);
        let lies = |n: &&Node| (n.cross.is_some() || matches!(n.kind, Kind::Can | Kind::Drawing | Kind::Print)) && held != Some(n.id);
        self.stage.iter().filter(lies).map(|n| n.id).collect()
    }
}
