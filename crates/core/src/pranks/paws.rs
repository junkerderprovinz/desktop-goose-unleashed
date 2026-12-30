//! Where his hands get him: up a window, onto the glass, and through the dark with a torch.

use std::cell::{Cell, RefCell};
use std::f64::consts::{PI, TAU};
use std::rc::Rc;

use kurbo::{Affine, Arc, BezPath, Circle, Ellipse, Point, Rect, Shape, Size, Vec2};
use peniko::{Color, Gradient};

use super::loot::{hold_still, on_his_feet, size_of, thing, upright};
use super::toys::floor;
use super::wild::{over, sheet};
use crate::art::{rgb, round};
use crate::canvas::{Canvas, Group};
use crate::mind::held;
use crate::motion::{along, ease, ease_in, ease_in_out, ease_out, mix, part, wave};
use crate::raccoon::{FEET, Pose, Stance, finger, fist, open};
use crate::script::next_frame;
use crate::shell::{Cue, WindowInFront};
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Play, World};

/// How long one pull with the arms takes him.
const PULL_MS: f64 = 420.;
/// The edge he climbs along, in his frame.
const GRIPS: f64 = 86.;
/// A roof needs this much room above it.
const HEADROOM: f64 = 126.;

fn climbing(age: f64) -> Pose {
    let swing = 13. * wave(age / PULL_MS / 2.);
    let hands = [fist(GRIPS, 58. + swing), fist(GRIPS + 2., 58. - swing)];
    Pose { dangling: age % PULL_MS < PULL_MS / 2., tail: 10. * wave(age / 600.), nod: -10., ..upright("calm", hands) }
}

/// Up the side of the window in front and onto its roof. Where no window can be seen it is the edge of the screen,
/// and he hangs from that by his feet.
pub(crate) fn climb(play: &Play) {
    play.perform(|play| async move {
        let window = play.front().await.filter(|window| play.with(|w| has_a_roof(w, window)));
        let _down = on_his_feet(&play);
        match window {
            Some(window) => onto_the_roof(&play, window).await,
            None => under_the_edge(&play).await,
        }
    });
}

fn has_a_roof(w: &World, window: &WindowInFront) -> bool {
    let Rect { x0, x1, y0, .. } = window.place;
    y0 >= HEADROOM && y0 < floor(w) - 60. && x1 - x0 > 160. && x1 > 100. && x0 < w.size.width - 100.
}

async fn haul(play: &Play, up_to: f64) {
    let (from, start) = play.with(|w| (w.g.at.y, w.now));
    let ms = ((from - up_to).max(0.) / 60. * PULL_MS).max(1.);
    over(play, ms, |w, age| {
        // Every pull gets him up by a bit, with a rest in between.
        let pulls = age / PULL_MS;
        let k = (pulls.floor() + ease_out(pulls.fract())) * PULL_MS / ms;
        w.g.at.y = mix(from, up_to, k.min(1.));
        let now = w.now - start;
        w.errand.as_mut().unwrap().posture = Some(climbing(now));
        if (age % PULL_MS) < w.dt * 1000. {
            w.take_of("paw", 4, 0.5);
        }
    })
    .await;
}

async fn onto_the_roof(play: &Play, window: WindowInFront) {
    let (dir, foot) = play.with(|w| {
        let place = window.place;
        // From the side with more room outside of it.
        let dir = if place.x0 > w.size.width - place.x1 { 1. } else { -1. };
        let edge = held(if dir > 0. { place.x0 } else { place.x1 }, 40., w.size.width - 40.);
        let x = edge - w.ahead(Point::new(GRIPS, 0.), dir);
        (dir, Point::new(x, held(place.y1, place.y0 + 60., floor(w)) - w.height()))
    });
    play.walk_to(foot).await;
    play.with(|w| w.g.dir = dir);
    let roof = window.place.y0 - FEET.y;
    haul(play, roof + 66.).await;
    let from = play.with(|w| w.g.at);
    let up = Point::new(from.x + dir * 62., roof);
    over(play, 520., |w, age| {
        let k = part(age, 520.);
        w.g.at = Point::new(mix(from.x, up.x, ease_in(k)), mix(from.y, up.y, ease_out(k)));
        w.errand.as_mut().unwrap().posture = Some(Pose { rise: 0.5, ..upright("sniff", [open(88., 80.); 2]) });
    })
    .await;
    play.with(|w| w.cue(Cue::Thump { level: 0.3 }));
    play.say("climbs", 2600.);
    let held_on = up.x - window.place.x0;
    if ride(play, window, held_on, 9000.).await {
        // Down on the other side.
        play.sound("whoosh");
    } else {
        play.with(World::honk);
    }
    drop_down(play, dir * 70.).await;
}

/// He sits there and goes wherever the window goes. Says whether it still was there in the end.
async fn ride(play: &Play, window: WindowInFront, x: f64, ms: f64) -> bool {
    let until = play.now() + ms;
    let mut last = window.place;
    while play.now() < until {
        let now = match play.front().await {
            Some(now) if now.id == window.id => now.place,
            _ => return false,
        };
        let moves = now != last;
        last = now;
        play.with(|w| {
            let x = x.min(now.width() - 60.).max(0.);
            w.g.at = Point::new(now.x0 + x, now.y0 - FEET.y);
            let age = w.now;
            let face = if moves {
                "wow"
            } else if age % 3900. < 140. {
                "blink"
            } else {
                "grin"
            };
            let sits = Pose {
                rise: 0.5,
                dangling: true,
                steps: Some(age / if moves { 500. } else { 2600. }),
                tail: -64. + if moves { 20. } else { 9. } * wave(age / if moves { 300. } else { 1900. }),
                lean: if moves { 6. * wave(age / 260.) } else { 0. },
                ..upright(face, [open(74., 118.), open(80., 116.)])
            };
            w.errand.as_mut().unwrap().posture = Some(sits);
        });
        for _ in 0..3 {
            next_frame().await;
        }
    }
    true
}

async fn under_the_edge(play: &Play) {
    let (dir, foot) = play.with(|w| {
        let dir = w.near_side();
        let edge = if dir > 0. { w.size.width } else { 0. };
        (dir, Point::new(edge - w.ahead(Point::new(GRIPS, 0.), dir), held(w.g.at.y, 60., floor(w) - w.height())))
    });
    play.walk_to(foot).await;
    play.with(|w| w.g.dir = dir);
    haul(play, -40.).await;
    // By his feet from up there, and along the edge towards the middle.
    let from = play.with(|w| {
        w.g.hanging = true;
        w.g.dir = -dir;
        w.g.at.y = -FEET.y;
        w.g.at.x
    });
    let to = from - dir * play.with(|w| w.size.width * w.between(0.15, 0.4));
    let calm = |w: &World| Pose { tail: 12. * wave(w.now / 900.), ..upright("grin", [open(70., 30.), open(76., 32.)]) };
    play.errand(|e| (e.pace, e.posture) = (Some(120.), Some(Pose::new(Stance::Fours, "grin"))));
    play.walk(to, -FEET.y).await;
    play.say("climbs", 2600.);
    over(play, 4200., |w, age| {
        let pose = calm(w);
        w.errand.as_mut().unwrap().posture = Some(pose);
        w.g.tilt = 7. * wave(age / 1700.);
    })
    .await;
    play.with(|w| {
        w.g.tilt = 0.;
        w.g.hanging = false;
        w.g.at.y = 0.;
        w.sound("whoosh");
    });
    drop_down(play, 0.).await;
}

async fn drop_down(play: &Play, aside: f64) {
    const MS: f64 = 560.;
    let (from, low) = play.with(|w| (w.g.at, floor(w) - w.height() - w.between(0., 60.)));
    let low = low.max(from.y);
    over(play, MS, |w, age| {
        let k = part(age, MS);
        w.g.at = Point::new(held(from.x + aside * k, 0., w.size.width - w.width()), mix(from.y, low, k * k));
        w.errand.as_mut().unwrap().posture = Some(Pose { dangling: true, ..upright("wow", [open(84., 40.), open(90., 38.)]) });
    })
    .await;
    play.with(|w| {
        w.cue(Cue::Thump { level: 0.9 });
        w.g.shivered = w.now;
        let errand = w.errand.as_mut().unwrap();
        errand.posture = Some(Pose::stooped("wow", [open(84., 110.), open(90., 108.)]));
    });
    play.wait(700.).await;
    play.errand(|e| e.posture = None);
}

const POTS: [(&str, Color); 3] = [("red", rgb(0xd1342b)), ("yellow", rgb(0xf2b01e)), ("blue", rgb(0x2467d6))];
/// His two palms on the glass, from the middle of his feet.
const PALMS: [Vec2; 2] = [Vec2::new(-31., -66.), Vec2::new(31., -66.)];
const PALM: Size = Size::new(40., 44.);

/// The print of a hand with its fingers spread.
fn palm(color: Color, mirrored: bool, c: &mut dyn Canvas) {
    if mirrored {
        c.begin(Group::Move(Affine::translate((PALM.width, 0.)) * Affine::FLIP_X));
    }
    let brush = color.into();
    c.fill(&Ellipse::new((20., 30.), (10., 9.), 0.1).to_path(0.1), &brush);
    // From the thumb to the little finger: how far each is turned and how long it is.
    for (turn, long) in [(-74., 14.), (-34., 19.), (-8., 21.), (17., 20.), (46., 16.)] {
        let way = Vec2::from_angle(f64::to_radians(turn - 90.));
        let mut finger = BezPath::new();
        finger.move_to(Point::new(20., 29.) + way * 9.);
        finger.line_to(Point::new(20., 29.) + way * (6. + long));
        c.stroke(&finger, &brush, &round(5.2));
    }
    if mirrored {
        c.end();
    }
}

fn print(w: &mut World, at: Point, mirrored: bool, color: Color) -> Id {
    let alpha = w.between(0.7, 0.9);
    let mut node = Node::new(Kind::Drawing, PALM, move |_, _, c| palm(color, mirrored, c));
    node.at = at - PALM.to_vec2() / 2.;
    node.alpha = alpha;
    node.turn = w.between(-14., 14.);
    w.stage.put(node, Depth::Ground, w.now)
}

/// Nose and hands on the glass. Then he paints on it with a finger, or with all ten.
pub(crate) fn glass(play: &Play) {
    play.perform(|play| async move {
        let spot = play.with(|w| {
            let Size { width, height } = w.size;
            Point::new(w.between(180., width - 300.), w.between(height * 0.3, height * 0.6))
        });
        play.walk_to(spot).await;
        hold_still(&play, Pose::new(Stance::Glass, "squash"));
        play.with(|w| {
            w.g.leaning_in = w.now + 260.;
            w.sound_at("knock", 0.6);
        });
        play.wait(1600.).await;
        if play.with(|w| w.rng.bool()) {
            on_the_mist(&play).await
        } else {
            in_colour(&play).await
        }
        play.errand(|e| e.posture = None);
    });
}

const MIST: Size = Size::new(164., 138.);
/// The middle of what he draws, in his frame, and how far his arm gets around it.
const CANVAS: Point = Point::new(102., 67.);
const FACE_R: f64 = 30.;
/// Until his hand has caught up with where he wants it.
const CATCH_UP_MS: f64 = 90.;

// A face in four strokes: round, both eyes and a mouth. Each as a way from 0 to 1 around the middle.
const FACE: [fn(f64) -> Vec2; 4] = [
    |k| Vec2::from_angle(-PI / 2. + k * TAU),
    |k| Vec2::new(-0.36, -0.34 + 0.24 * k),
    |k| Vec2::new(0.36, -0.34 + 0.24 * k),
    |k| Vec2::from_angle(PI * (0.86 - 0.72 * k)) * 0.58,
];

async fn on_the_mist(play: &Play) {
    let drawn = Rc::new(RefCell::new(BezPath::new()));
    let line = drawn.clone();
    let middle = play.with(|w| {
        w.sound("gust");
        w.errand.as_mut().unwrap().posture = Some(Pose::new(Stance::Glass, "wow"));
        let middle = w.spot(CANVAS);
        let corner = middle - MIST.to_vec2() / 2.;
        let pane = Node::new(Kind::Drawing, MIST, move |node, w, c| {
            const WHITE: Color = rgb(0xeef3f5);
            c.begin(Group::Fade(ease_out(part(node.age(w.now), 900.))));
            c.begin(Group::Move(Affine::scale_non_uniform(MIST.width, MIST.height)));
            let cloud = Gradient::new_radial((0.5, 0.5), 0.5).with_stops([(0.6, WHITE.with_alpha(0.92)), (1., WHITE.with_alpha(0.))]);
            c.fill(&Rect::new(0., 0., 1., 1.).to_path(0.1), &cloud.into());
            c.end();
            c.begin(Group::Erase);
            c.stroke(&line.borrow(), &Color::BLACK.into(), &round(6.));
            c.end();
            c.end();
        })
        .placed(corner.x, corner.y);
        let id = w.stage.put(pane, Depth::Ground, w.now);
        w.stage.fade(id, w.now + 16_000., 2000.);
        middle
    });
    play.wait(1100.).await;
    play.sound("squeak");
    let center = (MIST.to_vec2() / 2.).to_point();
    let mut from = CANVAS + Vec2::new(0., FACE_R);
    for (i, stroke) in FACE.into_iter().enumerate() {
        let ms = [1500., 260., 260., 800.][i];
        let tip = move |k: f64| CANVAS + stroke(k) * FACE_R;
        over(play, 300. + CATCH_UP_MS, |w, age| reach_for(w, from.lerp(tip(0.), ease_in_out(part(age, 300.))))).await;
        let on_the_pane = |w: &World| center + (w.fingertip() - middle);
        play.with(|w| drawn.borrow_mut().move_to(on_the_pane(w)));
        over(play, ms + CATCH_UP_MS, |w, age| {
            drawn.borrow_mut().line_to(on_the_pane(w));
            reach_for(w, tip(part(age, ms)));
        })
        .await;
        from = tip(1.);
    }
    play.with(|w| {
        w.sound_at("squeak", 0.6);
        w.errand.as_mut().unwrap().posture = Some(Pose::new(Stance::Glass, "grin"));
    });
    play.say("paws", 2600.);
    play.wait(2400.).await;
}

/// His finger goes to a point of his frame. His feet stay, and he leans towards it from the hips.
fn reach_for(w: &mut World, at: Point) {
    let hand = finger(at.x, at.y);
    let lean = (at.x - 96.) * 0.65;
    w.errand.as_mut().unwrap().posture = Some(Pose { hands: [hand; 2], lean, ..Pose::new(Stance::Painting, "sniff") });
}

async fn in_colour(play: &Play) {
    let (pots, home, side) = play.with(|w| {
        let mut x = 84.;
        let pots = POTS.map(|(name, _)| {
            let size = size_of(name);
            let at = w.in_front_of_him(size, x);
            x += size.width + 6.;
            w.stage.put(thing(name).placed(at.x, at.y), Depth::Before, w.now)
        });
        w.sound_at("clang-3", 0.4);
        (pots, w.g.at, w.g.dir)
    });
    let _empty = play.at_the_end(move |play| {
        play.with(|w| pots.iter().for_each(|pot| w.stage.fade(*pot, w.now + 2500., 800.)));
    });
    let prints = Rc::new(RefCell::new(Vec::<Id>::new()));
    let wet = prints.clone();
    let _dry = play.at_the_end(move |play| {
        play.with(|w| wet.borrow().iter().for_each(|id| w.stage.fade(*id, w.now + 14_000., 2000.)));
    });
    for (i, (_, color)) in POTS.into_iter().enumerate() {
        play.walk_to(home).await;
        play.errand(|e| e.pace = Some(170.));
        play.walk_to(home + Vec2::new(side * 34. * i as f64, 0.)).await;
        play.with(|w| w.g.dir = side);
        hold_still(play, Pose::stooped("grin", [open(88., 100.), open(94., 98.)]));
        play.wait(520.).await;
        play.cue(Cue::Splash);
        play.wait(220.).await;
        play.errand(|e| e.posture = None);
        for _ in 0..2 {
            let spot = play.with(|w| {
                let x = home.x + w.between(-240., 300.);
                let y = home.y + w.between(-150., 60.);
                Point::new(held(x, 10., w.size.width - 122.), held(y, 20., floor(w) - w.height()))
            });
            play.walk_to(spot).await;
            hold_still(play, Pose::new(Stance::Glass, "grin"));
            play.wait(260.).await;
            let both = play.with(|w| {
                w.sound_at("squeak", 0.3);
                w.cue(Cue::Thump { level: 0.2 });
                let feet = w.spot(FEET);
                PALMS.map(|at| print(w, feet + at, at.x > 0., color))
            });
            prints.borrow_mut().extend(both);
            play.wait(480.).await;
            play.errand(|e| e.posture = None);
        }
    }
    // He means to wipe it off, which does not make it any better.
    play.with(|w| w.sound("squeak"));
    let last: Vec<_> = prints.borrow().iter().rev().take(2).copied().collect();
    over(play, 1700., |w, age| {
        let wipe = wave(age / 560.);
        w.errand.as_mut().unwrap().posture = Some(Pose { nod: 4. * wipe, ..Pose::new(Stance::Waving, "angry") });
        for id in &last {
            if let Some(node) = w.stage.get_mut(*id) {
                let k = part(age, 1700.);
                (node.scale, node.alpha) = (Vec2::new(1. + 1.6 * k, 1. - 0.2 * k), mix(0.85, 0.5, k));
            }
        }
    })
    .await;
    hold_still(play, Pose::new(Stance::Toward, "wow"));
    play.say("paws", 2600.);
    play.wait(2400.).await;
}

const DARK: Color = rgb(0x04050c);
const FAR: f64 = 720.;
/// Where a torch is held, from the corner of its picture, and where its glass is from there.
pub(super) const HANDLE: Point = Point::new(14., 13.);
const GLASS: Point = Point::new(42.5, -1.);
/// Half of the height of the glass.
const WIDE: f64 = 10.;

/// The light of a torch, as wide as the glass where it begins.
pub(super) struct Light {
    glass: Point,
    ahead: Vec2,
    far: f64,
}

impl Light {
    /// `held` is where the torch is held. It points to the side of `dir`, turned downwards by `turn`.
    pub fn new(held: Point, turn: f64, dir: f64, far: f64) -> Self {
        let way = Affine::scale_non_uniform(dir, 1.) * Affine::rotate(turn);
        Self { glass: held + (way * GLASS).to_vec2(), ahead: (way * Point::new(1., 0.)).to_vec2(), far }
    }

    /// Its edges start at the rim of the glass and part by twice the angle.
    fn cone(&self, spread: f64) -> BezPath {
        let across = Vec2::new(-self.ahead.y, self.ahead.x) * WIDE;
        let from = self.glass - self.ahead * (WIDE / spread.tan());
        let reach = self.far + WIDE / spread.sin();
        let turn = self.ahead.atan2();
        let mut cone = BezPath::new();
        cone.move_to(self.glass - across);
        cone.line_to(from + Vec2::from_angle(turn - spread) * reach);
        cone.extend(Arc::new(from, (reach, reach), turn - spread, 2. * spread, 0.).append_iter(0.5));
        cone.line_to(self.glass + across);
        cone.close_path();
        cone
    }

    /// Several beams in each other leave no hard edge.
    pub fn draw(&self, color: Color, strength: f32, c: &mut dyn Canvas) {
        const BEAMS: u32 = 9;
        let alpha = 1. - (1. - strength).powf(1. / BEAMS as f32);
        for i in 0..BEAMS {
            let spread = 0.27 - 0.01 * f64::from(i);
            // Of different reach, or the steps in their brightness would add up to rings.
            let far = self.far as f32 * (1. - 0.035 * i as f32);
            let glow = Gradient::new_radial(self.glass, far).with_stops([
                (0., color.with_alpha(alpha)),
                (0.55, color.with_alpha(alpha * 0.7)),
                (1., color.with_alpha(0.)),
            ]);
            c.fill(&self.cone(spread), &glow.into());
        }
    }

    pub fn draw_glass(&self, c: &mut dyn Canvas) {
        let glass = |more: f64| Ellipse::new(self.glass, (3.5 + more, WIDE + more), self.ahead.atan2()).to_path(0.1);
        for (more, alpha) in [(7., 0.12), (4., 0.2), (1.5, 0.35)] {
            c.fill(&glass(more), &rgb(0xffeeb8).with_alpha(alpha).into());
        }
        c.fill(&glass(0.), &rgb(0xfffbe8).into());
    }
}

/// Two eyes in the dark, then a beam that goes looking for something worth having. A click puts the light back on.
pub(crate) fn torch(play: &Play) {
    play.perform(|play| async move {
        let caught = Rc::new(Cell::new(false));
        let light = Rc::new(Cell::new(None::<f64>));
        let (click, beam) = (caught.clone(), light.clone());
        let (torch, dark) = play.with(|w| {
            let mut torch = thing("torch");
            torch.pivot = HANDLE;
            torch.alpha = 0.;
            let torch = w.stage.put(torch, Depth::Before, w.now);
            w.take(torch);
            let dark = sheet(w, move |node, w, c| darkness(node, w, beam.get(), c)).on_tap(move |_, _| click.set(true));
            (torch, w.stage.put(dark, Depth::Top, w.now))
        });
        let _day = play.at_the_end(move |play| {
            play.remove(dark);
            play.remove(torch);
            play.errand(|e| e.held = None);
        });
        let seen = |ms: f64| {
            let (play, caught) = (play.clone(), caught.clone());
            async move {
                let until = play.now() + ms;
                while play.now() < until && !caught.get() {
                    next_frame().await;
                }
            }
        };
        seen(1900.).await;
        play.sound("tap");
        play.node(torch, |node| node.alpha = 1.);
        let start = play.now();
        play.errand(|e| e.pace = Some(110.));
        for _ in 0..4 {
            let spot = play.with(World::random_spot);
            play.with(|w| (w.g.target, w.g.arrived) = (Some(spot), false));
            while !caught.get() && !play.with(|w| w.g.arrived) {
                light.set(Some(sweep(&play, torch, start)));
                next_frame().await;
            }
            play.with(|w| w.g.target = None);
            let until = play.now() + 900.;
            while !caught.get() && play.now() < until {
                light.set(Some(sweep(&play, torch, start)));
                next_frame().await;
            }
        }
        play.sound("tap");
        play.with(|w| {
            w.stage.remove(dark);
            w.stage.remove(torch);
            let errand = w.errand.as_mut().unwrap();
            (errand.held, errand.posture) = (None, Some(Pose::new(Stance::Glass, "wow")));
            w.g.shivered = w.now;
        });
        play.wait(500.).await;
        play.say("torches", 2800.);
        play.wait(2600.).await;
    });
}

// Which way the light points, a bit up and a bit down.
fn sweep(play: &Play, torch: Id, start: f64) -> f64 {
    play.with(|w| {
        let angle = 0.42 * wave((w.now - start) / 3100.) - 0.06;
        let hands = [fist(84., 70.), fist(78., 76.)];
        w.errand.as_mut().unwrap().posture = Some(Pose { nod: angle.to_degrees() * 0.5, lean: 5., ..upright("sniff", hands) });
        if let Some(node) = w.stage.get_mut(torch) {
            node.turn = angle.to_degrees() * w.g.dir;
        }
        angle
    })
}

fn darkness(node: &Node, w: &World, light: Option<f64>, c: &mut dyn Canvas) {
    let age = node.age(w.now);
    c.begin(Group::Fade(ease_out(part(age, 350.))));
    c.fill(&w.size.to_rect().to_path(0.1), &DARK.with_alpha(0.95).into());
    let Some(angle) = light else {
        let open = along(&[(0., 1.), (0.92, 1.), (0.96, 0.1), (1., 1.)], age % 1700. / 1700., ease);
        for x in [56., 74.] {
            c.begin(Group::Move(Affine::translate(w.spot(Point::new(x, 47.)).to_vec2()) * Affine::scale_non_uniform(1., open)));
            c.shadow(Rect::new(-8., -8., 8., 8.), 8., 12., Color::from_rgba8(255, 226, 120, 153));
            c.fill(&Ellipse::new((0., 0.), (4.6, 5.6), 0.).to_path(0.1), &rgb(0xfff6c9).into());
            c.end();
        }
        return c.end();
    };
    let light = Light::new(w.beak(), angle, w.g.dir, FAR);
    c.begin(Group::Erase);
    light.draw(Color::BLACK, 0.97, c);
    // What spills around him.
    let around = Circle::new(w.beak() - Vec2::new(w.g.dir * 20., 0.), 110.);
    let spill =
        Gradient::new_radial(around.center, 110.).with_stops([(0., Color::BLACK.with_alpha(0.55)), (1., Color::BLACK.with_alpha(0.))]);
    c.fill(&around.to_path(0.1), &spill.into());
    c.end();
    light.draw(rgb(0xffe9a8), 0.38, c);
    light.draw_glass(c);
    c.end();
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::figure::Act;
    use crate::goose::tests::{goose, until};

    #[test]
    fn only_his_arm_follows_the_face_he_draws() {
        let mut raccoon = goose(json!({ "helper": "raccoon" }));
        raccoon.play.perform(|play| async move { on_the_mist(&play).await });
        let mut seen = vec![];
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| {
            if w.errand.as_ref().and_then(|e| e.posture).is_some_and(|pose| pose.stance == Stance::Painting) {
                seen.push((w.g.at, w.fingertip()));
            }
            w.errand.is_none()
        })));
        assert!(seen.iter().all(|(at, _)| *at == seen[0].0), "{:?}", seen[0].0);
        let across = |of: fn(Point) -> f64| {
            let all = seen.iter().map(|(_, tip)| of(*tip));
            all.clone().fold(f64::MIN, f64::max) - all.fold(f64::MAX, f64::min)
        };
        assert!(across(|tip| tip.x) > 1.8 * FACE_R && across(|tip| tip.y) > 1.8 * FACE_R);
    }

    #[test]
    fn he_looks_where_he_goes_between_his_prints() {
        for dir in [1., -1.] {
            let mut raccoon = goose(json!({ "helper": "raccoon" }));
            raccoon.play.with(|w| (w.g.at, w.g.dir) = (Point::new(900., 500.), dir));
            raccoon.play.perform(|play| async move { in_colour(&play).await });
            let mut was = raccoon.play.with(|w| w.g.at.x);
            let mut walked = 0;
            assert!(until(&mut raccoon, |r, _| r.play.with(|w| {
                let way = w.g.at.x - was;
                was = w.g.at.x;
                if w.g.act == Act::Walk && way.abs() > 1. {
                    walked += 1;
                    assert_eq!(w.g.dir, way.signum(), "at {:?}", w.g.at);
                }
                w.errand.is_none()
            })));
            assert!(walked > 100, "{walked}");
        }
    }

    #[test]
    fn the_light_leaves_a_torch_through_its_glass() {
        for (turn, dir) in [(0., 1.), (0.4, 1.), (-0.4, -1.)] {
            let light = Light::new(Point::new(300., 200.), turn, dir, FAR);
            assert!((light.glass.x - 300.) * dir > 35.);
            let corners =
                light.cone(0.2).elements().iter().filter_map(|part| part.end_point()).map(|at| at - light.glass).collect::<Vec<_>>();
            let rim = [corners[0], corners[corners.len() - 1]];
            assert!(rim.iter().all(|at| (at.hypot() - WIDE).abs() < 1e-6), "{rim:?}");
            assert!(corners.iter().all(|at| at.dot(light.ahead) > -1e-6), "{corners:?}");
        }
    }

    #[test]
    fn his_prints_fade_when_he_is_stopped_in_between() {
        let mut raccoon = goose(json!({ "helper": "raccoon", "mode": "quiet" }));
        raccoon.play.perform(|play| async move { in_colour(&play).await });
        let prints = |raccoon: &crate::Goose| raccoon.play.with(|w| w.stage.count(Kind::Drawing));
        assert!(until(&mut raccoon, |raccoon, _| prints(raccoon) > 0));
        raccoon.play.drop_everything();
        (0..1100).for_each(|_| drop(raccoon.step(16.)));
        assert_eq!(prints(&raccoon), 0);
    }
}
