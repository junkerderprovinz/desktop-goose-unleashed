//! What the raccoon gets up to on steroids.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kurbo::{Affine, BezPath, Point, Rect, Shape, Size, Vec2};
use peniko::Gradient;

use super::hats;
use super::loot::{bubble, hold_still, in_his_hand, on_his_feet, paint, size_of, thing, toss, upright};
use super::nonsense::{snores, walk_along};
use super::paws::{HANDLE, Light};
use super::toys::floor;
use super::wild::{Sway, over, sheet};
use crate::art::rgb;
use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::figure::{Act, STRIDE, WHOLE, draw_sprite, draw_upper_beak, grip_in};
use crate::mind::held;
use crate::motion::{beat, ease_in, ease_in_out, ease_out, mix, part, to_and_fro, wave};
use crate::raccoon::{self, FEET, Pose, Stance, TROT, Tool, fist, open};
use crate::script::next_frame;
use crate::shell::Cue;
use crate::stage::{Depth, Kind, Node};
use crate::world::{Play, World};

const GANG: usize = 5;
/// How high over their feet they carry something on their heads and hands.
const SHOULDERS: f64 = 96.;

/// What they carry off: a part of the screen, or a painting where nobody may look at the screen.
#[derive(Clone, Copy)]
struct Loot {
    part: Option<Rect>,
    size: Size,
}

impl Loot {
    fn draw(&self, into: Rect, c: &mut dyn Canvas) {
        let Some(part) = self.part else {
            let inside = Rect::new(
                into.x0 + into.width() * 0.13,
                into.y0 + into.height() * 0.15,
                into.x1 - into.width() * 0.13,
                into.y1 - into.height() * 0.15,
            );
            c.fill(&inside.to_path(0.1), &rgb(0x8fb7a8).into());
            c.picture(&Picture::of("props/duck"), WHOLE, Rect::from_center_size(inside.center(), Size::new(110., 110.)), Tint::None);
            return paint("frame", into, c);
        };
        c.shadow(into + Vec2::new(0., 8.), 8., 26., crate::art::SHADE);
        c.begin(Group::Clip(into.to_rounded_rect(8.).to_path(0.1)));
        c.picture(&Picture::Screen, part, into, Tint::None);
        c.end();
    }
}

struct Heist {
    dir: f64,
    /// How far the whole gang has come, measured at its middle.
    x: f64,
    ground: f64,
    walked: f64,
    moving: bool,
    loot: Loot,
    /// From where it was to over their heads.
    lifted: f64,
    from: Rect,
}

impl Heist {
    fn spacing(&self) -> f64 {
        (self.loot.size.width / GANG as f64).max(62.)
    }

    // The middle of one of them. The boss is in the middle of his gang.
    fn member(&self, i: usize) -> f64 {
        self.x + self.dir * (i as f64 - (GANG - 1) as f64 / 2.) * self.spacing()
    }

    fn carried(&self) -> Rect {
        let bob = 2. * wave(self.walked / 40.);
        let low = self.ground - SHOULDERS + bob;
        let over = Rect::from_origin_size((self.x - self.loot.size.width / 2., low - self.loot.size.height), self.loot.size);
        let k = ease_in_out(self.lifted);
        let mix = |a: f64, b: f64| mix(a, b, k);
        Rect::new(mix(self.from.x0, over.x0), mix(self.from.y0, over.y0), mix(self.from.x1, over.x1), mix(self.from.y1, over.y1))
    }

    fn draw(&self, w: &World, c: &mut dyn Canvas) {
        if self.lifted > 0. {
            self.loot.draw(self.carried(), c);
        }
        let member = |i: usize, c: &mut dyn Canvas, draw: &dyn Fn(&Pose, &mut dyn Canvas)| {
            let mut pose = gang_pose(w.now + 370. * i as f64, i, self.lifted);
            pose.steps = self.moving.then_some(self.walked / 80. + i as f64 * 0.27);
            c.begin(Group::Move(Affine::translate((self.member(i) - FEET.x, self.ground - FEET.y))));
            raccoon::facing(self.dir, c, |c| draw(&pose, c));
            c.end();
        };
        // They leave their tools where they are once they have their hands full.
        let tools = 1. - part(self.lifted, 0.3) as f32;
        let tool = |c: &mut dyn Canvas, draw: &dyn Fn(&mut dyn Canvas)| {
            if tools > 0. {
                c.begin(Group::Fade(tools.into()));
                draw(c);
                c.end();
            }
        };
        for i in (0..GANG).filter(|i| *i != GANG / 2) {
            member(i, c, &|pose, c| {
                if i == 0 {
                    tool(c, &|c| paint("sack", Rect::from_origin_size(SACK - Vec2::new(33., 19.), size_of("sack")), c));
                }
                raccoon::draw(pose, &mut |_| {}, c);
                if i == 1 {
                    tool(c, &|c| paint("rope", Rect::from_origin_size(ROPE - Vec2::new(38., 6.), size_of("rope")), c));
                    raccoon::draw_near_arm(pose, c);
                }
            });
        }
        // The two in front have the ladder between them, seen from a little above.
        let rail = self.ground - FEET.y + LADDER.y;
        let middle = Point::new((self.member(3) + self.member(4)) / 2. + self.dir * (LADDER.x - FEET.x), rail);
        tool(c, &|c| {
            let size = size_of("ladder");
            let lying = Affine::scale_non_uniform(1., 0.55) * Affine::rotate(std::f64::consts::FRAC_PI_2);
            c.begin(Group::Move(Affine::translate(middle.to_vec2()) * lying));
            paint("ladder", Rect::from_center_size(Point::new(size.width / 2. - 4., 0.), size), c);
            c.end();
        });
        for i in [3, 4] {
            member(i, c, &|pose, c| raccoon::draw_near_arm(pose, c));
        }
    }
}

/// Where the hand in front holds the neck of the sack, the coil of rope over his shoulder and the upper rail of the ladder.
const SACK: Point = Point::new(16., 67.);
const ROPE: Point = Point::new(58., 60.);
const LADDER: Point = Point::new(68., 97.);

/// The one at this place in the gang, with a tool in his hand or, once it is lifted, with the loot over his head.
fn gang_pose(now: f64, i: usize, lifted: f64) -> Pose {
    let face = if now % 3700. < 140. { "blink" } else { "grin" };
    let far = 3. * wave(now / 700.);
    let near = match i {
        0 => fist(SACK.x, SACK.y),
        1 => fist(ROPE.x, ROPE.y),
        3 | 4 => fist(LADDER.x, LADDER.y),
        _ => open(84., 72. + far),
    };
    let up = ease_in_out(part(lifted, 0.35));
    let raised = [fist(26., 41.), fist(80., 41.)];
    let hand = |tool: raccoon::Hand, raised: raccoon::Hand| raccoon::Hand {
        at: tool.at.lerp(raised.at, up),
        grip: if up < 0.5 { tool.grip } else { raised.grip },
    };
    Pose { lean: 9. * (1. - up), ..upright(face, [hand(near, raised[0]), hand(open(90., 66. - far), raised[1])]) }
}

/// Five of them carry off a picture of the window in front, with the law close behind.
pub(crate) fn heist(play: &Play) {
    play.perform(|play| async move {
        let window = play.front().await;
        let shot = play.with(|w| w.copies_screen) && window.is_some() && play.screenshot().await;
        let gang = play.with(|w| {
            let screen = w.size;
            let place = window
                .filter(|_| shot)
                .map(|window| window.place.intersect(screen.to_rect()))
                .filter(|r| r.width() > 200. && r.height() > 120.);
            let (from, part) = match place {
                Some(r) => (r, Some(Rect::new(r.x0 / screen.width, r.y0 / screen.height, r.x1 / screen.width, r.y1 / screen.height))),
                None => (Rect::from_center_size((screen.width / 2., screen.height * 0.4), size_of("frame")), None),
            };
            let k = (620. / from.width()).min(screen.height * 0.42 / from.height()).min(1.);
            let dir = -w.near_side();
            let ground = held(from.y1 + 30., screen.height * 0.6, floor(w));
            let gang = Heist { dir, x: 0., ground, walked: 0., moving: true, loot: Loot { part, size: from.size() * k }, lifted: 0., from };
            Rc::new(RefCell::new(gang))
        });
        let (dir, ground, reach) = {
            let gang = gang.borrow();
            (gang.dir, gang.ground, gang.spacing() * GANG as f64 / 2. + 80.)
        };
        let feet = move |w: &World, x: f64| Point::new(x - w.ahead(FEET, dir), ground - FEET.y);
        let away = play.with(|w| if dir > 0. { feet(w, -reach) } else { feet(w, w.size.width + reach) });
        play.walk_to(away).await;
        let seen = gang.clone();
        let id = play.put(Node::new(Kind::Prop, Size::ZERO, move |_, w, c| seen.borrow().draw(w, c)), Depth::Behind);
        let _busted = play.at_the_end(move |play| play.remove(id));
        let _back = on_his_feet(&play);
        let follow = {
            let gang = gang.clone();
            move |w: &mut World| {
                let mut gang = gang.borrow_mut();
                let x = w.spot(FEET).x;
                gang.walked += (x - gang.x).abs();
                gang.x = x;
                let mut pose = gang_pose(w.now, GANG / 2, gang.lifted);
                pose.nod = 0.;
                w.errand.as_mut().unwrap().posture = Some(pose);
            }
        };
        play.with(|w| {
            w.g.dir = dir;
            gang.borrow_mut().x = w.spot(FEET).x;
            w.errand.as_mut().unwrap().pace = Some(190.);
        });
        let under = play.with(|w| feet(w, gang.borrow().from.center().x));
        walk_along(&play, under, follow.clone()).await;
        gang.borrow_mut().moving = false;
        play.say("heists", 1700.);
        play.wait(1500.).await;
        play.with(|w| w.sound("snap"));
        over(&play, 900., |w, age| {
            gang.borrow_mut().lifted = part(age, 900.).max(0.001);
            follow(w);
        })
        .await;
        play.with(|w| w.cue(Cue::Thump { level: 0.7 }));
        play.wait(300.).await;
        gang.borrow_mut().moving = true;
        play.with(|w| {
            police(w, dir, ground);
            w.errand.as_mut().unwrap().pace = Some(230.);
        });
        let out = play.with(|w| if dir > 0. { feet(w, w.size.width + reach + 60.) } else { feet(w, -reach - 60.) });
        let honked = Cell::new(play.now());
        walk_along(&play, out, |w| {
            follow(w);
            if w.now - honked.get() > 750. {
                honked.set(w.now);
                w.voice_of_hers(1.1);
            }
        })
        .await;
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.posture, errand.pace) = (None, None);
        });
        play.wait(1200.).await;
        let home = play.with(|w| w.way_back_in(dir));
        play.walk_to(home).await;
        play.say("heistsOver", 2600.);
        play.wait(2000.).await;
    });
}

/// Lady Honk in uniform, with a searchlight.
fn police(w: &mut World, dir: f64, ground: f64) {
    const LATE_MS: f64 = 900.;
    const SPEED: f64 = 330.;
    let width = w.size.width + 500.;
    let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        let run = (node.age(w.now) - LATE_MS).max(0.) / 1000. * SPEED;
        let feet = if dir > 0. { run - 160. } else { w.size.width + 160. - run };
        let col = (run / STRIDE * 8.) as u32 & 7;
        c.begin(Group::Move(Affine::translate((feet, ground)) * Affine::scale_non_uniform(dir, 1.) * Affine::translate((-69., -150.))));
        draw_sprite(col, 1, 1., c);
        hats::on_double("goose-police", col, 1, c);
        let held = grip_in(col, 1);
        let turn = 0.05 + 0.12 * wave(w.now / 900.);
        let light = Light::new(held, turn, 1., 460.);
        light.draw(rgb(0xffeeb0), 0.6, c);
        c.begin(Group::Move(Affine::translate(held.to_vec2()) * Affine::rotate(turn) * Affine::translate(-HANDLE.to_vec2())));
        paint("torch", size_of("torch").to_rect(), c);
        c.end();
        light.draw_glass(c);
        draw_upper_beak(col, 1, c);
        c.end();
    };
    let mut node = Node::new(Kind::Prop, Size::ZERO, look);
    node.ends = Some(w.now + LATE_MS + width / SPEED * 1000.);
    w.stage.put(node, Depth::Behind, w.now);
}

const RUBBISH: [&str; 10] = ["carton", "carton-open", "tin", "peel", "crumple", "carton", "fish", "pizza", "boot", "sock"];
const FALL_MS: f64 = 900.;

struct Piece {
    name: &'static str,
    at: Point,
    turn: f64,
    scale: f64,
    /// When it comes down, and when it is blown away.
    falls: f64,
    blown: Option<f64>,
    fly: Vec2,
}

struct Heap {
    pieces: Vec<Piece>,
    /// The side where the heap is high.
    high: f64,
    width: f64,
    ground: f64,
    top: f64,
}

impl Heap {
    fn new(w: &mut World) -> Self {
        let high = -w.near_side();
        let mut heap =
            Self { pieces: vec![], high, width: w.size.width, ground: floor(w) + 26., top: held(w.size.height * 0.46, 180., 520.) };
        const STEP: f64 = 58.;
        let columns = (heap.width / STEP) as usize + 1;
        for i in 0..columns {
            let x = i as f64 * STEP;
            let mut up = 0.;
            while up < heap.height(x) {
                let name = RUBBISH[w.rng.usize(..RUBBISH.len())];
                let at = Point::new(x + w.between(-16., 16.), heap.ground - up - 18.);
                heap.pieces.push(Piece {
                    name,
                    at,
                    turn: w.between(-3., 3.),
                    scale: w.between(1., 1.5),
                    falls: up * 2.6 + w.between(0., 420.),
                    blown: None,
                    fly: Vec2::new(w.between(700., 1300.), w.between(-900., -250.)),
                });
                up += 44.;
            }
        }
        heap
    }

    /// How high it lies at a place.
    fn height(&self, x: f64) -> f64 {
        let far = if self.high < 0. { x } else { self.width - x } / self.width;
        self.top * (1. - far).clamp(0., 1.).powf(1.5)
    }

    fn draw(&self, age: f64, now: f64, c: &mut dyn Canvas) {
        for piece in &self.pieces {
            let k = part(age - piece.falls, FALL_MS);
            if k <= 0. {
                continue;
            }
            let mut at = Point::new(piece.at.x, mix(-90., piece.at.y, ease_in(k)));
            let mut turn = piece.turn - 2. * (1. - k);
            if let Some(since) = piece.blown {
                let s = (now - since).max(0.) / 1000.;
                at += Vec2::new(piece.fly.x * self.high * s, piece.fly.y * s + 500. * s * s);
                turn += self.high * 7. * s;
                if s > 2.2 {
                    continue;
                }
            }
            c.begin(Group::Move(Affine::translate(at.to_vec2()) * Affine::rotate(turn) * Affine::scale(piece.scale)));
            paint(piece.name, Rect::from_center_size(Point::ZERO, size_of(piece.name)), c);
            c.end();
        }
    }
}

/// A mountain of rubbish comes down, he rides it on the lid of a bin, and then he does clean up.
pub(crate) fn avalanche(play: &Play) {
    play.perform(|play| async move {
        let heap = play.with(|w| Rc::new(RefCell::new(Heap::new(w))));
        let high = heap.borrow().high;
        let away = play.with(|w| Point::new(w.beyond(high).x + high * 40., w.g.at.y));
        play.walk_to(away).await;
        let _back = on_his_feet(&play);
        let seen = heap.clone();
        let id =
            play.put(Node::new(Kind::Prop, Size::ZERO, move |node, w, c| seen.borrow().draw(node.age(w.now), w.now, c)), Depth::Behind);
        let _gone = play.at_the_end(move |play| {
            play.with(|w| {
                w.sway = None;
                w.hum("wind", 0., 0.2);
                w.stage.fade(id, w.now, 700.);
            });
        });
        play.with(|w| {
            w.sound("crash");
            if !w.calm {
                w.sway = Some(Sway::Quake { since: w.now });
            }
        });
        play.wait(2500.).await;
        play.with(|w| w.sway = None);
        // On the lid, down the whole slope.
        play.with(|w| {
            w.g.dir = -high;
            w.sound("scrape");
        });
        let size = size_of("lid");
        let lid = play.with(|w| {
            let mut node = thing("lid");
            node.scale = Vec2::new(1., 0.6);
            w.stage.put(node, Depth::Before, w.now)
        });
        let _lid = play.at_the_end(move |play| play.with(|w| w.stage.fade(lid, w.now, 300.)));
        const RIDE_MS: f64 = 2600.;
        over(&play, RIDE_MS, |w, age| {
            let k = ease_in(part(age, RIDE_MS)) * 0.6 + 0.4 * part(age, RIDE_MS);
            let heap = heap.borrow();
            let edge = if high < 0. { -80. } else { heap.width + 80. };
            let goal = if high < 0. { heap.width * 0.86 } else { heap.width * 0.14 };
            let x = mix(edge, goal, k);
            let top = |x: f64| heap.ground - 26. - heap.height(x);
            let slope = (top(x + 30.) - top(x - 30.)).atan2(60.);
            let hop = 10. * to_and_fro(age, 190.);
            let feet = Point::new(x, top(x) - 14. - hop);
            w.g.tilt = slope.to_degrees();
            w.g.at = Point::new(feet.x - w.ahead(FEET, w.g.dir), feet.y - FEET.y);
            let hands = [open(84., 44. + 6. * wave(age / 300.)), open(40., 50. - 6. * wave(age / 340.))];
            w.errand.as_mut().unwrap().posture = Some(Pose { lean: -8., tail: 12. * wave(age / 240.), ..upright("shout", hands) });
            if let Some(node) = w.stage.get_mut(lid) {
                node.at = feet + Vec2::new(0., 8.) - size.to_vec2() / 2.;
                node.turn = slope.to_degrees();
            }
        })
        .await;
        play.with(|w| {
            w.g.tilt = 0.;
            w.take_of("clang", 4, 1.);
            w.stage.fade(lid, w.now, 300.);
            w.errand.as_mut().unwrap().posture = None;
        });
        play.say("avalanches", 2200.);
        play.wait(1700.).await;
        // The whole heap goes out on the side it came from.
        let blower = play.with(|w| {
            w.g.dir = high;
            let size = size_of("blower");
            let mut node = thing("blower");
            node.pivot = Point::new(size.width * 0.3, 6.);
            let id = w.stage.put(node, Depth::Before, w.now);
            w.take(id);
            w.hum("wind", 2.6, 0.2);
            let errand = w.errand.as_mut().unwrap();
            errand.pace = Some(520.);
            errand.posture = Some(upright("angry", [fist(82., 78.), fist(92., 88.)]));
            id
        });
        let _off = play.at_the_end(move |play| {
            play.remove(blower);
            play.errand(|e| e.held = None);
        });
        let end = play.with(|w| Point::new(if high < 0. { w.size.width * 0.2 } else { w.size.width * 0.8 - w.width() }, w.g.at.y));
        walk_along(&play, end, |w| {
            let reach = w.middle() + high * 420.;
            let now = w.now;
            for piece in heap.borrow_mut().pieces.iter_mut().filter(|p| p.blown.is_none() && (p.at.x - reach) * high < 0.) {
                piece.blown = Some(now);
            }
        })
        .await;
        for piece in heap.borrow_mut().pieces.iter_mut().filter(|p| p.blown.is_none()) {
            piece.blown = Some(play.now() + (piece.at.x - end.x).abs() * 0.8);
        }
        play.wait(2300.).await;
        play.with(|w| {
            w.hum("wind", 0., 0.4);
            w.stage.remove(blower);
            let errand = w.errand.as_mut().unwrap();
            (errand.held, errand.posture, errand.pace) = (None, None, None);
        });
        play.say("avalanchesOver", 2400.);
        play.wait(1600.).await;
    });
}

/// How the foam stands: how far it has risen, and what has been wiped off again.
struct Suds {
    level: f64,
    lanes: usize,
    lane: usize,
    wiped: f64,
    leftward: bool,
    puffs: Vec<(Point, f64)>,
}

impl Suds {
    fn new(w: &mut World) -> Self {
        let lanes = (w.size.height / 230.).ceil().max(2.) as usize;
        let puffs = (0..90).map(|_| (Point::new(w.between(0., w.size.width), w.between(0., w.size.height)), w.between(0.7, 1.7))).collect();
        Self { level: 0., lanes, lane: 0, wiped: 0., leftward: false, puffs }
    }

    /// What is still covered.
    fn covered(&self, screen: Size) -> BezPath {
        let high = screen.height / self.lanes as f64;
        let y = high * self.lane as f64;
        let mut rest = BezPath::new();
        let (x0, x1) = if self.leftward { (0., screen.width - self.wiped) } else { (self.wiped, screen.width) };
        for r in [Rect::new(x0, y, x1, y + high), Rect::new(0., y + high, screen.width, screen.height + 40.)] {
            if r.x1 > r.x0 && r.y1 > r.y0 {
                rest.extend(r.path_elements(0.1));
            }
        }
        rest
    }

    fn draw(&self, w: &World, c: &mut dyn Canvas) {
        let screen = w.size;
        let top = mix(screen.height + 40., -60., self.level);
        c.begin(Group::Clip(self.covered(screen)));
        let body = Rect::new(0., top, screen.width, screen.height + 40.);
        let shade = Gradient::new_linear((0., top), (0., screen.height))
            .with_stops([rgb(0xfafdff).with_alpha(0.96), rgb(0xd7eaf5).with_alpha(0.96)]);
        c.fill(&body.to_path(0.1), &shade.into());
        let foam = size_of("foam");
        for &(at, scale) in self.puffs.iter().filter(|(at, _)| at.y > top + 30.) {
            paint("foam", Rect::from_center_size(at + Vec2::new(3. * wave(w.now / 2100. + at.x), 0.), foam * scale), c);
        }
        let across = (screen.width / 62.) as usize + 2;
        for i in 0..across {
            let x = i as f64 * 62.;
            let y = top + 8. * wave(w.now / 1700. + i as f64 * 0.37);
            paint("foam", Rect::from_center_size((x, y), foam * (1.1 + 0.3 * wave(i as f64 * 0.61))), c);
        }
        c.end();
    }
}

/// The whole screen fills with foam. He skates through it on two brushes and wipes it clear again.
pub(crate) fn foam(play: &Play) {
    play.perform(|play| async move {
        let suds = play.with(|w| Rc::new(RefCell::new(Suds::new(w))));
        let seen = suds.clone();
        let id = play.with(|w| {
            let node = sheet(w, move |_, w, c| seen.borrow().draw(w, c));
            w.sound("wash");
            w.stage.put(node, Depth::Behind, w.now)
        });
        let _dry = play.at_the_end(move |play| {
            play.with(|w| w.stage.fade(id, w.now, 600.));
        });
        let _back = on_his_feet(&play);
        hold_still(&play, upright("grin", [open(84., 66.), open(90., 62.)]));
        let last = Cell::new(0.);
        over(&play, 3600., |w, age| {
            suds.borrow_mut().level = ease_in_out(part(age, 3600.));
            if age - last.get() > 130. {
                last.set(age);
                let at = Point::new(w.between(0., w.size.width), mix(w.size.height, 0., part(age, 3600.)));
                bubble(w, at);
            }
            if age % 1200. < w.dt * 1000. {
                w.cue(Cue::Splash);
            }
        })
        .await;
        play.say("foams", 2200.);
        skate(&play).await;
        wipe(&play, &suds).await;
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.posture, errand.pace) = (None, None);
        });
        play.say("foamsOver", 2400.);
        play.wait(1600.).await;
    });
}

// On two brushes, once across and back.
async fn skate(play: &Play) {
    let brushes = play.with(|w| {
        let look = |_: &Node, w: &World, c: &mut dyn Canvas| {
            let size = size_of("brush");
            for (x, lag) in [(38., 0.), (70., 0.5)] {
                let at = w.spot(Point::new(x + 9. * wave(w.now / 520. + lag), FEET.y + 2.));
                paint("brush", Rect::from_center_size(at, size), c);
            }
        };
        w.stage.put(Node::new(Kind::Prop, Size::ZERO, look), Depth::Before, w.now)
    });
    let _off = play.at_the_end(move |play| play.remove(brushes));
    play.with(|w| w.errand.as_mut().unwrap().pace = Some(620.));
    let first = play.with(|w| -w.near_side());
    for (i, side) in [first, -first, first].into_iter().enumerate() {
        play.sound(if i == 1 { "slide" } else { "squeak" });
        let goal = play.with(|w| {
            let x = if side > 0. { w.size.width - w.width() - 20. } else { 20. };
            Point::new(x, w.between(120., floor(w) - w.height()))
        });
        let last = Cell::new(0.);
        walk_along(play, goal, |w| {
            let swing = wave(w.now / 520.);
            let hands = [open(78. + 14. * swing, 62.), open(60. - 14. * swing, 60.)];
            w.errand.as_mut().unwrap().posture = Some(Pose { lean: 12., tail: 10. * swing, dangling: true, ..upright("shout", hands) });
            if w.now - last.get() > 60. {
                last.set(w.now);
                let at = w.spot(Point::new(30., FEET.y - 4.));
                bubble(w, at);
            }
        })
        .await;
    }
}

async fn wipe(play: &Play, suds: &Rc<RefCell<Suds>>) {
    const LONG: f64 = 66.;
    let (lanes, high) = play.with(|w| {
        let lanes = suds.borrow().lanes;
        (lanes, w.size.height / lanes as f64)
    });
    let rubber = play.with(|w| {
        let k = high / LONG;
        let look = move |_: &Node, w: &World, c: &mut dyn Canvas| {
            // Its blade stands upright at the edge of the foam.
            let hands = w.beak();
            c.begin(Group::Move(
                Affine::translate(hands.to_vec2()) * Affine::rotate(w.g.dir * std::f64::consts::FRAC_PI_2) * Affine::scale(k),
            ));
            paint_squeegee(c);
            c.end();
        };
        w.stage.put(Node::new(Kind::Prop, Size::ZERO, look), Depth::Before, w.now)
    });
    let _off = play.at_the_end(move |play| play.remove(rubber));
    hold_still(play, upright("angry", [fist(88., 68.), fist(80., 72.)]));
    // From his hands to the blade.
    let ahead = 44. * high / LONG;
    let mut dir = play.with(|w| if w.middle() < w.size.width / 2. { 1. } else { -1. });
    for lane in 0..lanes {
        let y = high * (lane as f64 + 0.5) - 68.;
        let grip = Point::new(88., 68.);
        let (start, end) = play.with(|w| {
            let at = |blade: f64| blade - dir * ahead - w.ahead(grip, dir);
            if dir > 0. { (at(0.), at(w.size.width + 10.)) } else { (at(w.size.width), at(-10.)) }
        });
        play.with(|w| {
            let mut suds = suds.borrow_mut();
            (suds.lane, suds.wiped, suds.leftward) = (lane, 0., dir < 0.);
            w.errand.as_mut().unwrap().pace = Some(900.);
        });
        play.walk(start, y).await;
        play.with(|w| {
            w.g.dir = dir;
            w.sound_at("squeak", 0.7);
            w.errand.as_mut().unwrap().pace = Some((w.size.width / 1.5).max(700.));
        });
        walk_along(play, Point::new(end, y), |w| {
            let blade = w.g.at.x + w.ahead(grip, dir) + dir * ahead;
            suds.borrow_mut().wiped = if dir > 0. { blade } else { w.size.width - blade }.max(0.);
        })
        .await;
        dir = -dir;
    }
    suds.borrow_mut().lane = lanes;
}

fn paint_squeegee(c: &mut dyn Canvas) {
    // The handle ends in his hands, the blade is ahead.
    paint("squeegee", Rect::new(-33., -48., 33., 7.), c);
}

/// What he hits, in his frame.
#[derive(Clone, Copy)]
struct Hit {
    /// Where his stick lands, and where his hand is then.
    at: Point,
    palm: Point,
    clip: &'static str,
    level: f64,
}

const fn target(at: [f64; 2], palm: [f64; 2], clip: &'static str, level: f64) -> Hit {
    Hit { at: Point::new(at[0], at[1]), palm: Point::new(palm[0], palm[1]), clip, level }
}

const DRUM: Hit = target([114., 86.], [79., 73.], "drum", 1.);
const CYMBAL: Hit = target([123., 34.], [90., 53.], "clang-4", 0.8);
const SAUCEPAN: Hit = target([135., 56.], [97., 64.], "clang-1", 0.6);
const PAN: Hit = target([134., 98.], [97., 83.], "clang-3", 0.6);
const KIT: [Hit; 4] = [DRUM, SAUCEPAN, PAN, CYMBAL];
const BEAT_MS: f64 = 165.;
/// The hand in front has the drum, the one behind his snout everything higher up.
#[rustfmt::skip]
const SOLO: [[Option<Hit>; 2]; 16] = [
    [Some(DRUM), None], [None, Some(SAUCEPAN)], [Some(DRUM), None], [None, Some(PAN)],
    [Some(DRUM), Some(CYMBAL)], [None, Some(SAUCEPAN)], [Some(DRUM), Some(PAN)], [Some(DRUM), None],
    [Some(DRUM), Some(CYMBAL)], [None, Some(SAUCEPAN)], [Some(DRUM), Some(PAN)], [None, Some(SAUCEPAN)],
    [Some(DRUM), Some(CYMBAL)], [Some(DRUM), None], [Some(DRUM), Some(PAN)], [Some(DRUM), Some(SAUCEPAN)],
];
const STICKS: [&str; 2] = ["spoon", "ladle"];
const STICK: f64 = 46.;

/// One hand and its stick at some point of the solo, counted in beats: on to the next thing in a bow, and down on the beat.
fn stroke(side: usize, at: f64) -> (Point, Tool) {
    let hit = |beat: i64| SOLO[beat.rem_euclid(SOLO.len() as i64) as usize][side].map(|hit| (beat as f64, hit));
    let now = at.floor() as i64;
    let (last, from) = (0..).find_map(|i| hit(now - i)).unwrap();
    let (next, to) = (1..).find_map(|i| hit(now + i)).unwrap();
    let k = part(at - last, next - last);
    let over = ease_in_out(k);
    let up = (next - last).min(2.) / 2. * (4. * k * (1. - k)).powf(0.8);
    let palm = from.palm.lerp(to.palm, over) - Vec2::new(2., 9.) * up;
    let way = |hit: Hit| (hit.at - hit.palm).atan2();
    (palm, Tool { name: STICKS[side], turn: mix(way(from), way(to), over) - 1.1 * up, long: STICK })
}

fn drumming(at: f64, face: &'static str) -> Pose {
    let [near, far] = [0, 1].map(|side| stroke(side, at));
    Pose {
        nod: 9. * wave(at / 4.),
        lean: 3. * wave(at / 8.),
        tail: 14. * wave(at / 4.),
        tools: [Some(near.1), Some(far.1)],
        ..upright(face, [fist(near.0.x, near.0.y), fist(far.0.x, far.0.y)])
    }
}

/// Pots, lids and a washtub make a drum kit.
pub(crate) fn pots(play: &Play) {
    play.perform(|play| async move {
        let spot = play.with(|w| Point::new(held(w.g.at.x, 60., w.size.width - 260.), held(w.g.at.y, 60., floor(w) - w.height())));
        play.walk_to(spot).await;
        let hit = Rc::new(RefCell::new([f64::MIN; KIT.len()]));
        let last = hit.clone();
        let kit = play.with(|w| {
            w.g.dir = 1.;
            w.take_of("clang", 4, 0.7);
            let feet = w.spot(FEET);
            let shaking = move |i: usize, w: &World| {
                let age = w.now - last.borrow()[i];
                5. * wave(age / 90.) * (1. - part(age, 260.))
            };
            let kit = Node::new(Kind::Prop, Size::ZERO, move |_, w, c| draw_kit(feet, &|i| shaking(i, w), c));
            w.stage.put(kit, Depth::Behind, w.now)
        });
        let _packed = play.at_the_end(move |play| {
            play.with(|w| {
                w.sway = None;
                w.stage.fade(kit, w.now + 1200., 700.);
            });
        });
        let ready = |play: &Play, face, hands: [raccoon::Hand; 2], turns: [f64; 2]| {
            let tools = [0, 1].map(|i| Some(Tool { name: STICKS[i], turn: turns[i], long: STICK }));
            hold_still(play, Pose { tools, ..upright(face, hands) });
        };
        ready(&play, "grin", [fist(82., 72.), fist(94., 68.)], [-0.9, -0.6]);
        play.wait(500.).await;
        play.say("pots", 1600.);
        // Two clicks of the sticks give the beat.
        for _ in 0..2 {
            ready(&play, "grin", [fist(82., 70.), fist(90., 68.)], [-1., -1.7]);
            play.sound("tap");
            play.wait(BEAT_MS).await;
            ready(&play, "grin", [fist(80., 72.), fist(96., 70.)], [-0.7, -1.2]);
            play.wait(BEAT_MS).await;
        }
        let start = play.now();
        let mut done = 0;
        let beats = 64;
        while done < beats {
            play.with(|w| {
                let at = (w.now - start) / BEAT_MS;
                while done < beats && done as f64 <= at {
                    for thing in SOLO[done % SOLO.len()].into_iter().flatten() {
                        w.sound_at(thing.clip, thing.level);
                        let i = KIT.iter().position(|h| h.clip == thing.clip).unwrap();
                        hit.borrow_mut()[i] = w.now;
                    }
                    if done % 4 == 0 && !w.calm {
                        w.sway = Some(Sway::Quake { since: w.now });
                    } else if done % 4 == 2 {
                        w.sway = None;
                    }
                    done += 1;
                }
                let face = if beat(w.now, 660.) { "shout" } else { "grin" };
                // His arms follow a little late.
                w.errand.as_mut().unwrap().posture = Some(drumming(at + 20. / BEAT_MS, face));
            });
            next_frame().await;
        }
        play.with(|w| {
            w.sway = None;
            w.sound_at("clang-4", 1.);
            w.sound_at("drum", 1.);
            *hit.borrow_mut() = [w.now; KIT.len()];
        });
        ready(&play, "shout", [fist(60., 38.), fist(88., 46.)], [-2., -1.]);
        play.wait(900.).await;
        // Who needs sticks after a solo like that.
        play.with(|w| w.sound("whoosh"));
        for (i, speed) in [(0, Vec2::new(-260., -520.)), (1, Vec2::new(330., -480.))] {
            let (from, ground) = play.with(|w| (w.spot([Point::new(60., 24.), Point::new(94., 30.)][i]), w.spot(FEET).y + 6.));
            toss(&play, STICKS[i], from, speed, ground);
        }
        hold_still(&play, upright("grin", [open(60., 36.), open(90., 42.)]));
        play.wait(700.).await;
        // A bow for the audience.
        hold_still(&play, Pose::stooped("grin", [open(60., 104.), open(80., 100.)]));
        play.wait(1100.).await;
        play.errand(|e| e.posture = None);
        play.say("potsOver", 2400.);
        play.wait(1600.).await;
    });
}

fn draw_kit(feet: Point, shake: &dyn Fn(usize) -> f64, c: &mut dyn Canvas) {
    let put = |name: &str, x: f64, bottom: f64, k: f64, turn: f64, c: &mut dyn Canvas| {
        let size = size_of(name) * k;
        let middle = feet + Vec2::new(x - FEET.x, bottom - FEET.y - size.height / 2.);
        c.begin(Group::Move(Affine::translate(middle.to_vec2()) * Affine::rotate(turn.to_radians())));
        paint(name, Rect::from_center_size(Point::ZERO, size), c);
        c.end();
    };
    let pole = size_of("pole");
    let stand = feet + Vec2::new(128. - FEET.x, 2.);
    paint("pole", Rect::new(stand.x - pole.width / 2., stand.y - 98., stand.x + pole.width / 2., stand.y), c);
    let lid = Point::new(stand.x + 2., stand.y - 101.);
    c.begin(Group::Move(
        Affine::translate(lid.to_vec2()) * Affine::rotate((2. * shake(3) - 5.).to_radians()) * Affine::scale_non_uniform(0.6, 0.42),
    ));
    paint("lid", Rect::from_center_size(Point::ZERO, size_of("lid")), c);
    c.end();
    put("carton", 166., 138., 0.95, 0., c);
    put("saucepan", 166., 77., 0.9, shake(1), c);
    put("pan", 148., 126., 0.62, 78. + shake(2), c);
    put("bin", 114., 142., 0.52, 0.4 * shake(0), c);
}

const CUPS: usize = 5;
/// How fast five coffees make him, in pixels per second.
const RUSH: f64 = 2300.;

/// The way round the screen for his feet: along the floor, up one wall, over the ceiling and down the other.
struct Round {
    room: Rect,
    dir: f64,
}

impl Round {
    fn length(&self) -> f64 {
        2. * (self.room.width() + self.room.height())
    }

    /// Where his feet are and how he is turned, after some way from the middle of the floor.
    fn at(&self, way: f64) -> (Point, f64) {
        let (width, height) = (self.room.width(), self.room.height());
        let s = (way + width / 2.).rem_euclid(self.length());
        let (x, y, turn) = if s < width {
            (s, height, 0.)
        } else if s < width + height {
            (width, height - (s - width), -90.)
        } else if s < 2. * width + height {
            (width - (s - width - height), 0., -180.)
        } else {
            (0., s - 2. * width - height, -270.)
        };
        let x = if self.dir > 0. { x } else { width - x };
        (self.room.origin() + Vec2::new(x, y), turn * self.dir)
    }
}

/// Five coffees, then once around everything, several of him at a time.
pub(crate) fn coffee(play: &Play) {
    play.perform(|play| async move {
        let low = play.with(|w| Point::new(w.size.width / 2. - FEET.x, floor(w) - w.height()));
        play.walk_to(low).await;
        let _back = on_his_feet(&play);
        let ground = low.y + FEET.y;
        let hand = in_his_hand(&play);
        let cups = play.with(|w| {
            w.g.dir = 1.;
            let size = size_of("coffee");
            let row = (0..CUPS).map(|i| {
                let at = w.in_front_of_him(size, 96. + 30. * i as f64);
                w.stage.put(thing("coffee").placed(at.x, at.y), Depth::Before, w.now)
            });
            row.collect::<Vec<_>>()
        });
        let left = Rc::new(RefCell::new(cups));
        let rest = left.clone();
        let _gone = play.at_the_end(move |play| {
            play.with(|w| {
                w.stage.remove(hand);
                rest.borrow().iter().for_each(|cup| w.stage.remove(*cup));
            });
        });
        for i in 0..CUPS {
            let Some(&cup) = left.borrow().first() else { break };
            let tremble = i as f64 * 0.7;
            let shaky = |w: &World| Vec2::new(tremble * wave(w.now / 47.), tremble * wave(w.now / 61.));
            let from = play.with(|w| w.stage.get(cup).map_or(Point::ZERO, |n| n.at));
            let size = size_of("coffee");
            let ms = 700. - 80. * i as f64;
            over(&play, ms, |w, age| {
                let k = ease_out(part(age, 220.));
                let shake = shaky(w);
                let tip = ease_in_out(part(age - 220., 200.));
                let hands = [fist(80. + shake.x, 60. + shake.y - 6. * tip), fist(84. - shake.x, 62. - 6. * tip)];
                let face = if tip > 0.5 { "blink" } else { "grin" };
                w.errand.as_mut().unwrap().posture = Some(Pose { nod: -16. * tip, ..upright(face, hands) });
                let hand = w.beak() - size.to_vec2() / 2.;
                if let Some(node) = w.stage.get_mut(cup) {
                    (node.at, node.turn) = (from.lerp(hand, k), -62. * tip);
                }
                if age >= 260. && age - w.dt * 1000. < 260. {
                    w.sound_at("slurp", 0.8);
                }
            })
            .await;
            left.borrow_mut().remove(0);
            let from = play.with(|w| {
                w.stage.remove(cup);
                w.g.shivered = w.now;
                w.beak()
            });
            let speed = play.with(|w| Vec2::new(-w.between(260., 520.), -w.between(420., 640.)));
            toss(&play, "coffee", from, speed, ground);
            // The next ones come to him.
            for cup in left.borrow().iter() {
                play.node(*cup, |node| node.at.x -= 30.);
            }
        }
        over(&play, 1500., |w, age| {
            let k = age / 1500.;
            let shake = 3.5 * k;
            let hands = [open(84. + shake * wave(age / 43.), 70. + shake * wave(age / 57.)), open(88. - shake * wave(age / 51.), 66.)];
            let pose = Pose {
                lean: 1.6 * k * wave(age / 39.),
                nod: 4. * k * wave(age / 53.),
                tail: 20. * k * wave(age / 80.),
                ..upright("wow", hands)
            };
            w.errand.as_mut().unwrap().posture = Some(pose);
        })
        .await;
        play.say("coffees", 1500.);
        rush(&play, ground).await;
        play.with(|w| {
            w.g.tilt = 0.;
            w.errand.as_mut().unwrap().posture = None;
        });
        over(&play, 1300., |w, age| {
            let sway = 9. * wave(age / 500.);
            let hands = [open(82. + sway, 60.), open(50. - sway, 62.)];
            w.errand.as_mut().unwrap().posture = Some(Pose { lean: sway, nod: -sway, ..upright("wow", hands) });
        })
        .await;
        play.errand(|e| e.posture = None);
        let snoring = play.with(|w| {
            w.cue(Cue::Thump { level: 0.8 });
            w.act(Act::Sleep, None);
            w.snore(0.7, 0.3);
            let node = snores(w).placed(w.across(88.), w.g.at.y + 62.);
            w.stage.put(node, Depth::Top, w.now)
        });
        let _awake = play.at_the_end(move |play| {
            play.with(|w| {
                w.snore(0., 0.08);
                w.stage.remove(snoring);
                if w.g.act == Act::Sleep {
                    w.act(Act::Idle, None);
                }
            });
        });
        play.wait(7000.).await;
        play.with(World::startle);
        play.say("coffeesOver", 2400.);
        play.wait(600.).await;
    });
}

async fn rush(play: &Play, ground: f64) {
    const TRAIL: [f64; 5] = [70., 140., 215., 295., 380.];
    let round = play.with(|w| Round { room: Rect::new(0., 0., w.size.width, ground), dir: 1. });
    let far = round.length() * 2.;
    let ms = far / RUSH * 1000.;
    let way = Rc::new(Cell::new(0.));
    let seen = way.clone();
    let round = Rc::new(round);
    let track = round.clone();
    let doubles = play.put(
        Node::new(Kind::Prop, Size::ZERO, move |_, _, c| {
            for (i, back) in TRAIL.iter().enumerate().rev() {
                let s = seen.get() - back;
                if s < 0. {
                    continue;
                }
                let (feet, turn) = track.at(s);
                let pose = Pose { steps: Some(s / TROT / 2.), ..Pose::new(Stance::Fours, "shout") };
                c.begin(Group::Fade(0.55 - 0.1 * i as f64));
                c.begin(Group::Move(
                    Affine::translate(feet.to_vec2()) * Affine::rotate(f64::to_radians(turn)) * Affine::translate(-FEET.to_vec2()),
                ));
                raccoon::draw(&pose, &mut |_| {}, c);
                c.end();
                c.end();
            }
        }),
        Depth::Behind,
    );
    let _one = play.at_the_end(move |play| play.remove(doubles));
    play.with(|w| w.sound("whoosh"));
    let last = Cell::new(0.);
    over(play, ms, |w, age| {
        let s = far * part(age, ms);
        way.set(s);
        let (feet, turn) = round.at(s);
        w.g.dir = 1.;
        w.g.tilt = turn;
        w.g.at = feet - FEET.to_vec2();
        let pose = Pose { steps: Some(s / TROT / 2.), tail: 10. * wave(s / 160.), ..Pose::new(Stance::Fours, "shout") };
        w.errand.as_mut().unwrap().posture = Some(pose);
        if s - last.get() > 900. {
            last.set(s);
            w.sound_at("whoosh", 0.5);
        }
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stick_lands_on_the_beat() {
        for (beat, hits) in SOLO.iter().enumerate() {
            for (side, hit) in hits.iter().enumerate() {
                let Some(hit) = hit else { continue };
                let (palm, stick) = stroke(side, beat as f64);
                let end = palm + Vec2::from_angle(stick.turn) * stick.long * Tool::AHEAD;
                assert!(end.distance(hit.at) < 3., "{} on beat {beat}: {end:?}", hit.clip);
            }
        }
    }
}
