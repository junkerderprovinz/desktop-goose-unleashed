//! The raccoon's own mischief, all of it done with his hands: the wash, the bin, the shell game and the safe.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use kurbo::{Affine, Arc, BezPath, Circle, Point, QuadBez, Rect, Shape, Size, Vec2};

use super::basics::catch_up;
use super::nonsense::snapshot;
use super::scraps;
use super::toys::floor;
use super::wild::over;
use crate::art::{WHITE, rgb, round};
use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::figure::{Act, STRIDE, WHOLE, draw_sprite, pose};
use crate::mind::held;
use crate::motion::{ease_in, ease_out, mix, part, to_and_fro, wave};
use crate::raccoon::{FEET, PUSH, Pose, Stance, finger, fist, open, push};
use crate::script::next_frame;
use crate::shell::Cue;
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Play, World};

/// Everything he brings along, and how large it is.
#[rustfmt::skip]
const THINGS: [(&str, f64, f64); 44] = [
    ("tub", 72., 64.), ("foam", 90., 59.), ("soap", 28., 20.), ("peg", 9., 30.), ("pole", 30., 145.),
    ("candy1", 44., 77.), ("candy2", 34., 74.), ("candy3", 7., 88.),
    ("bin", 86., 121.), ("lid", 94., 54.), ("peel", 40., 31.), ("fish", 48., 36.), ("core", 26., 37.), ("crumple", 32., 31.),
    ("tin", 26., 48.), ("sock", 30., 40.), ("pizza", 42., 33.), ("boot", 38., 45.), ("carton", 66., 71.), ("carton-open", 84., 77.),
    ("cup", 44., 61.), ("nut", 22., 24.), ("coffee", 26., 40.), ("water", 30., 44.), ("cookie", 30., 24.),
    ("magnifier", 42., 43.), ("typewriter", 66., 59.), ("saucepan", 74., 33.), ("pan", 48., 74.), ("ladle", 17., 53.), ("spoon", 14., 60.),
    ("torch", 58., 24.), ("safe", 108., 117.), ("safe-open", 132., 116.), ("sack", 66., 81.), ("frame", 300., 250.),
    ("blue", 38., 44.), ("red", 36., 45.), ("yellow", 36., 45.),
    ("ladder", 58., 141.), ("rope", 52., 39.), ("blower", 88., 50.), ("brush", 50., 26.), ("squeegee", 66., 55.),
];

pub(crate) fn size_of(name: &str) -> Size {
    THINGS.iter().find(|thing| thing.0 == name).map_or(Size::ZERO, |&(_, width, height)| Size::new(width, height))
}

pub(crate) fn paint(name: &str, into: Rect, c: &mut dyn Canvas) {
    c.picture(&Picture::Ours(format!("props/loot/{name}").into()), WHOLE, into, Tint::None);
}

pub(crate) fn thing(name: &'static str) -> Node {
    Node::new(Kind::Prop, size_of(name), move |node, w, c| node.pop(w, c, |c| paint(name, node.size.to_rect(), c)))
}

/// Draws on the picture of his head.
pub(super) fn on_his_head(name: &str, sideways: bool, c: &mut dyn Canvas) {
    let size = size_of(name) * if name == "lid" { 0.8 } else { 1. };
    let crown = match (name, sideways) {
        // The nut is behind his ear.
        ("nut", true) => Point::new(12., 22.),
        ("nut", false) => Point::new(52., 18.),
        (_, true) => Point::new(23., 10.),
        (_, false) => Point::new(28.5, 9.),
    };
    paint(name, Rect::from_center_size(crown, size), c);
}

impl World {
    /// The corner for a thing that stands on his ground, with its near side at `x` in his frame.
    pub(super) fn in_front_of_him(&self, size: Size, x: f64) -> Point {
        let near = self.spot(Point::new(x, FEET.y));
        Point::new(if self.g.dir > 0. { near.x } else { near.x - size.width }, near.y - size.height)
    }

    /// A place on the ground with this much room before him and behind him.
    fn room(&self, before: f64, behind: f64) -> Point {
        let (left, right) = if self.g.dir > 0. { (behind, before) } else { (before, behind) };
        let x = held(self.g.at.x, left, self.size.width - self.width() - right);
        Point::new(x, held(self.g.at.y, 70., floor(self) - self.height()))
    }

    pub(super) fn face(&mut self, x: f64) {
        self.g.dir = if x < self.middle() { -1. } else { 1. };
    }
}

pub(super) fn hold_still(play: &Play, pose: Pose) {
    play.errand(|e| e.posture = Some(pose));
}

pub(super) fn upright(face: &'static str, hands: [crate::raccoon::Hand; 2]) -> Pose {
    Pose { hands, ..Pose::new(Stance::Upright, face) }
}

/// Lets him move by himself again when a prank breaks off half way through the air.
pub(super) fn on_his_feet(play: &Play) -> impl Drop + use<> {
    play.at_the_end(|play| {
        play.with(|w| {
            (w.g.hanging, w.g.tilt, w.g.hidden) = (false, 0., false);
            w.g.at.x = held(w.g.at.x, 0., w.size.width - w.width());
            w.g.at.y = held(w.g.at.y, 0., floor(w) - w.height());
        });
    })
}

/// Throws something that lands on the ground and lies there for a while.
pub(super) fn toss(play: &Play, name: &'static str, from: Point, speed: Vec2, ground: f64) {
    const GRAVITY: f64 = 1500.;
    let id = play.with(|w| {
        let size = size_of(name);
        let mut node = thing(name).litter().placed(from.x - size.width / 2., from.y - size.height / 2.);
        node.fades = Some((w.now + 20_000., 1500.));
        w.stage.put(node, Depth::Top, w.now)
    });
    let me = play.clone();
    play.aside(async move {
        let mut speed = speed;
        let spin = speed.x * 0.8;
        loop {
            let lies = me.with(|w| {
                let (dt, width) = (w.dt, w.size.width);
                let node = w.stage.get_mut(id)?;
                speed.y += GRAVITY * dt;
                node.at += speed * dt;
                node.at.x = held(node.at.x, 0., width - node.size.width);
                node.turn += spin * dt;
                let low = ground - node.size.height;
                if node.at.y < low {
                    return Some(false);
                }
                node.at.y = low;
                speed = Vec2::new(speed.x * 0.5, -speed.y * 0.3);
                let over = speed.y > -60.;
                w.cue(Cue::Thump { level: if over { 0.1 } else { 0.25 } });
                Some(over)
            });
            if lies != Some(false) {
                return;
            }
            next_frame().await;
        }
    });
}

/// How long what he pushed in stays when he is done with it, and how long it takes to fade.
const STAYS: (f64, f64) = (5000., 1200.);

/// Goes off the screen and comes back pushing something heavy, up to where he has room for it. It fades some time
/// after the guard goes.
async fn push_in(play: &Play, name: &'static str, drags: &'static str, y: f64) -> (Id, impl Drop + use<>) {
    // His hands are on it, his snout is not.
    const NEAR: f64 = PUSH.x + 2.;
    let side = play.with(|w| w.near_side());
    let size = size_of(name);
    let away = play.with(|w| Point::new(w.beyond(side).x + side * size.width, y));
    play.walk_to(away).await;
    let id = play.with(|w| {
        w.g.dir = -side;
        let at = w.in_front_of_him(size, NEAR);
        let node = Node::new(Kind::Prop, size, move |node, _, c| paint(name, node.size.to_rect(), c)).placed(at.x, at.y);
        w.stage.put(node, Depth::Before, w.now)
    });
    let gone = play.at_the_end(move |play| play.with(|w| w.stage.fade(id, w.now + STAYS.0, STAYS.1)));
    hold_still(play, Pose::braced("grin", [push(PUSH.x, PUSH.y), push(PUSH.x, PUSH.y - 10.)]));
    play.errand(|e| (e.pace, e.drags) = (Some(120.), Some(drags)));
    let goal = play.with(|w| {
        let way = w.size.width * w.between(0.2, 0.4);
        Point::new(if side < 0. { way } else { w.size.width - w.width() - way }, y)
    });
    super::nonsense::walk_along(play, goal, |w| {
        let at = w.in_front_of_him(size, NEAR);
        let turn = 2. * wave(w.g.walked / 41.);
        if let Some(node) = w.stage.get_mut(id) {
            (node.at, node.turn) = (at, turn);
        }
    })
    .await;
    play.with(|w| {
        w.cue(Cue::Thump { level: 0.6 });
        if let Some(node) = w.stage.get_mut(id) {
            node.turn = 0.;
        }
        let errand = w.errand.as_mut().unwrap();
        (errand.posture, errand.pace, errand.drags) = (None, None, None);
    });
    (id, gone)
}

/// A bubble of soap that rises and bursts.
pub(super) fn bubble(w: &mut World, at: Point) {
    let (r, ms) = (w.between(3., 10.), w.between(900., 2200.));
    let (drift, rise) = (w.between(-40., 40.), w.between(50., 130.));
    let mut node = Node::new(Kind::Prop, Size::new(2. * r, 2. * r), move |node, w, c| {
        let k = part(node.age(w.now), ms);
        let ball = Circle::new((r + drift * k + 4. * wave(k * 3.), r - rise * ease_out(k)), r * (0.4 + 0.6 * ease_out(k)));
        c.fill(&ball.to_path(0.1), &rgb(0xdff3fb).with_alpha(0.45).into());
        c.stroke(&ball.to_path(0.1), &WHITE.with_alpha(0.9).into(), &round(1.2));
        let glint = Circle::new(ball.center - Vec2::new(r * 0.35, r * 0.35), r * 0.18);
        c.fill(&glint.to_path(0.1), &WHITE.into());
    })
    .placed(at.x - r, at.y - r);
    node.ends = Some(w.now + ms);
    w.stage.put(node, Depth::Top, w.now);
}

fn drip(w: &mut World, at: Point, ground: f64) {
    const MS: f64 = 700.;
    let fall = (ground - at.y).max(10.);
    let mut node = Node::new(Kind::Prop, Size::new(6., 8.), move |node, w, c| {
        let k = ease_in(part(node.age(w.now), MS));
        let drop = crate::art::path("M0 5.4A3 4.6 0 0 1 6 5.4A3 3 0 0 1 0 5.4Z");
        c.begin(Group::Move(Affine::translate((0., fall * k))));
        c.fill(&drop, &rgb(0x8ccbe8).into());
        c.end();
    })
    .placed(at.x - 3., at.y);
    node.ends = Some(w.now + MS);
    w.stage.put(node, Depth::Top, w.now);
}

const TUB_AT: f64 = 76.;
/// Where the line starts and ends behind the tub, in his frame.
const LINE: [f64; 2] = [190., 520.];
const PEGS: usize = 3;
const CARRYING: [crate::raccoon::Hand; 2] = [fist(84., 66.), fist(89., 63.)];

/// The line between two poles, sagging in the middle.
#[derive(Clone, Copy)]
struct Line(QuadBez);

impl Line {
    fn new(w: &World) -> Self {
        let high = |x| w.spot(Point::new(x, FEET.y - 138.));
        let (from, to) = (high(LINE[0]), high(LINE[1]));
        Self(QuadBez::new(from, from.midpoint(to) + Vec2::new(0., 34.), to))
    }

    fn peg(&self, i: usize) -> Point {
        use kurbo::ParamCurve;
        self.0.eval((i as f64 + 0.5) / PEGS as f64)
    }

    fn draw(&self, c: &mut dyn Canvas) {
        let size = size_of("pole");
        for end in [self.0.p0, self.0.p2] {
            paint("pole", Rect::from_origin_size((end.x - size.width / 2., end.y - 7.), size), c);
        }
        c.stroke(&self.0.to_path(0.1), &rgb(0xd9c7a3).into(), &round(2.4));
    }
}

impl World {
    // Something hangs from his hands, or bobs up and down between them.
    fn dangle(&mut self, id: Id, shift: Vec2) {
        let hands = self.beak() + shift;
        if let Some(node) = self.stage.get_mut(id) {
            let half = node.size.height * node.scale.y / 2.;
            node.at = hands + Vec2::new(0., half - 8.) - node.size.to_vec2() / 2.;
        }
    }

    // How small a thing gets in the wash.
    fn shrink(&mut self, id: Id) {
        if let Some(node) = self.stage.get_mut(id) {
            let k = (84. / node.size.width.max(node.size.height)).min(1.);
            (node.scale, node.turn) = (Vec2::new(k, k), 0.);
        }
    }

    fn laundry(&self) -> Vec<Id> {
        let washable = |id: &Id| {
            let node = self.stage.get(*id);
            node.is_some_and(|n| matches!(n.kind, Kind::Scrap | Kind::Stick | Kind::Egg | Kind::Ball | Kind::Duck))
        };
        self.around().into_iter().filter(washable).take(PEGS).collect()
    }
}

/// He washes what lies around and hangs it up. Cotton candy does not take it well.
pub(crate) fn tub(play: &Play) {
    play.perform(|play| async move {
        let home = play.with(|w| {
            w.g.dir = -w.near_side();
            w.room(LINE[1] - w.width() + 20., 0.)
        });
        play.walk_to(home).await;
        let (tub, line, poles, dir) = play.with(|w| {
            w.g.dir = -w.near_side();
            let at = w.in_front_of_him(size_of("tub"), TUB_AT);
            let tub = w.stage.put(thing("tub").placed(at.x, at.y), Depth::Before, w.now);
            let line = Line::new(w);
            let poles = w.stage.put(Node::new(Kind::Prop, Size::ZERO, move |_, _, c| line.draw(c)), Depth::Ground, w.now);
            w.cue(Cue::Splash);
            (tub, line, poles, w.g.dir)
        });
        let wet = Rc::new(RefCell::new(vec![]));
        let hung = wet.clone();
        let _dries = play.at_the_end(move |play| {
            play.with(|w| w.stage.fade(tub, w.now + 1500., 800.));
            play.aside(dry(play.clone(), hung.take(), poles));
        });
        let washing = play.with(|w| w.laundry());
        let mut dirty: Vec<_> = washing.into_iter().map(Some).collect();
        if dirty.is_empty() {
            dirty = vec![None, None];
        }
        for (i, found) in dirty.into_iter().enumerate() {
            let id = match found {
                Some(id) => {
                    if !catch_up(&play, id, beside_a_thing).await {
                        continue;
                    }
                    play.with(|w| {
                        let x = w.stage.get(id).map_or(0., |n| n.bounds().center().x);
                        w.face(x);
                        w.act(Act::Reach, Some(480.));
                    });
                    play.wait(420.).await;
                    if play.with(|w| w.stage.get(id).is_none() || w.holds(id)) {
                        continue;
                    }
                    id
                }
                None => play.with(|w| w.stage.put(thing(["sock", "boot"][i]).litter(), Depth::Before, w.now)),
            };
            wet.borrow_mut().push((id, None));
            play.with(|w| {
                w.shrink(id);
                w.stage.shift(id, Depth::Before);
            });
            hold_still(&play, upright("grin", CARRYING));
            super::nonsense::walk_along(&play, home, |w| w.dangle(id, Vec2::ZERO)).await;
            play.with(|w| w.g.dir = dir);
            scrub(&play, id, 1700.).await;
            hold_still(&play, upright("calm", CARRYING));
            let peg = line.peg(i);
            let under = play.with(|w| Point::new(peg.x - w.ahead(Point::new(84., 0.), dir), home.y));
            super::nonsense::walk_along(&play, under, |w| w.dangle(id, Vec2::ZERO)).await;
            hold_still(&play, upright("grin", [open(84., 40.), open(88., 42.)]));
            over(&play, 350., |w, _| w.dangle(id, Vec2::ZERO)).await;
            play.with(|w| {
                let Some(node) = w.stage.get_mut(id) else { return };
                let half = node.size.height * node.scale.y / 2.;
                node.at = peg + Vec2::new(0., half) - node.size.to_vec2() / 2.;
                w.sound_at("snap", 0.4);
                w.stage.shift(id, Depth::Behind);
                let at = peg - Vec2::new(4.5, 8.);
                let pin = w.stage.put(thing("peg").placed(at.x, at.y), Depth::Before, w.now);
                wet.borrow_mut().last_mut().unwrap().1 = Some((pin, peg));
            });
            play.errand(|e| e.posture = None);
            play.walk_to(home).await;
            play.with(|w| w.g.dir = dir);
        }
        if play.with(|w| w.chance(0.6)) {
            candy(&play).await;
        }
    });
}

fn beside_a_thing(w: &World, id: Id) -> Option<Point> {
    let place = w.stage.get(id)?.bounds();
    let dir = if place.center().x > w.middle() { 1. } else { -1. };
    let low = w.reach_low();
    let x = place.center().x - w.ahead(low, dir);
    Some(Point::new(held(x, 0., w.size.width - w.width()), held(place.y1 - 10. - low.y, 20., floor(w) - w.height())))
}

async fn scrub(play: &Play, id: Id, ms: f64) {
    play.with(|w| {
        w.cue(Cue::Splash);
        w.sound("wash");
    });
    let last = Cell::new(0.);
    over(play, ms, |w, age| {
        let rub = 5. * wave(age / 260.);
        let hands = [fist(92. + rub, 82.), fist(95. - rub, 80.)];
        w.errand.as_mut().unwrap().posture = Some(Pose { lean: 9., nod: 10., ..upright("sniff", hands) });
        let at = w.spot(Point::new(112. + rub, 86.));
        if let Some(node) = w.stage.get_mut(id) {
            node.at = at - node.size.to_vec2() / 2.;
            node.turn = 14. * wave(age / 340.);
        }
        if age - last.get() > 110. {
            last.set(age);
            let x = w.between(-26., 26.);
            bubble(w, at + Vec2::new(x, -14.));
        }
    })
    .await;
    play.node(id, |node| node.turn = 0.);
}

// Paper stays until somebody takes it away, his own socks do not.
fn take_down(w: &mut World, id: Id) {
    w.put_down(id);
    if w.stage.get(id).is_some_and(|n| n.kind == Kind::Prop) {
        w.stage.fade(id, w.now + 20_000., 1500.);
    }
}

/// Lets everything drip for a while and drops it then. What was never hung up lands right where it is.
async fn dry(play: Play, wet: Vec<(Id, Option<(Id, Point)>)>, poles: Id) {
    const DRYING_MS: f64 = 14_000.;
    let ground = play.with(|w| floor(w));
    play.with(|w| wet.iter().filter(|(_, peg)| peg.is_none()).for_each(|(id, _)| take_down(w, *id)));
    let hung: Vec<_> = wet.into_iter().filter_map(|(id, peg)| Some((id, peg?))).collect();
    let end = play.now() + if hung.is_empty() { 0. } else { DRYING_MS };
    let mut next = 0.;
    while play.now() < end {
        play.with(|w| {
            for (i, &(id, (_, peg))) in hung.iter().enumerate() {
                let turn = 3. * wave(w.now / 2300. + i as f64 * 0.3);
                // Somebody may have taken it down.
                if let Some(node) = w.stage.get_mut(id).filter(|n| (n.bounds().center().x - peg.x).abs() < 2.) {
                    node.turn = turn;
                    if w.now > next {
                        let low = node.bounds().center() + Vec2::new(0., node.size.height * node.scale.y / 2.);
                        drip(w, low, (peg.y + 138.).min(ground));
                    }
                }
            }
            if w.now > next {
                next = w.now + 420.;
            }
        });
        next_frame().await;
    }
    play.with(|w| {
        w.stage.fade(poles, w.now, 500.);
        for (id, (pin, _)) in hung {
            w.stage.remove(pin);
            take_down(w, id);
        }
    });
}

async fn candy(play: &Play) {
    let shown = Rc::new(Cell::new("candy1"));
    let look = shown.clone();
    let id = play.with(|w| {
        let node = Node::new(Kind::Prop, size_of("candy1"), move |node, _, c| {
            let size = size_of(look.get());
            let corner = Point::new((node.size.width - size.width) / 2., node.size.height - size.height);
            paint(look.get(), Rect::from_origin_size(corner, size), c);
        });
        w.sound("chirp-1");
        w.stage.put(node, Depth::Before, w.now)
    });
    let _gone = play.at_the_end(move |play| play.remove(id));
    let show = |face, nod: f64| {
        hold_still(play, Pose { nod, ..upright(face, [fist(84., 72.), fist(80., 88.)]) });
    };
    let in_hand = |w: &mut World| {
        let at = w.beak() + Vec2::new(0., 18.);
        if let Some(node) = w.stage.get_mut(id) {
            node.at = at - Vec2::new(node.size.width / 2., node.size.height);
        }
    };
    show("grin", 0.);
    over(play, 1300., |w, _| in_hand(w)).await;
    play.with(|w| w.sound("wash"));
    let melting = shown.clone();
    over(play, 2000., |w, age| {
        melting.set(if age < 500. {
            "candy1"
        } else if age < 1200. {
            "candy2"
        } else {
            "candy3"
        });
        let dip = 24. * to_and_fro(age, 330.);
        w.errand.as_mut().unwrap().posture = Some(Pose { lean: 8., ..upright("calm", [fist(90., 66. + dip), fist(86., 78. + dip)]) });
        let at = w.beak() + Vec2::new(w.g.dir * 10., 16.);
        if let Some(node) = w.stage.get_mut(id) {
            node.at = at - Vec2::new(node.size.width / 2., node.size.height);
        }
        if w.chance(0.12) {
            let at = w.spot(Point::new(112., 72.));
            bubble(w, at);
        }
    })
    .await;
    show("wow", 4.);
    over(play, 1500., |w, _| in_hand(w)).await;
    // It has to be in there somewhere.
    play.with(|w| w.sound("wash"));
    over(play, 1800., |w, age| {
        let rub = 9. * wave(age / 300.);
        let hands = [open(90. + rub, 84.), open(94. - rub, 82.)];
        w.errand.as_mut().unwrap().posture = Some(Pose { lean: 10., nod: 16., ..upright("wow", hands) });
        if let Some(node) = w.stage.get_mut(id) {
            node.alpha = 0.;
        }
    })
    .await;
    play.errand(|e| e.posture = Some(upright("wow", [open(84., 84.), open(90., 82.)])));
    play.say("candies", 2600.);
    play.wait(2400.).await;
}

const TRASH: [&str; 8] = ["peel", "fish", "core", "crumple", "tin", "sock", "pizza", "boot"];
/// How far below its top edge the front rim of the bin is.
const RIM: f64 = 31.;

// The bin below its rim, so that whatever is in it comes out between the two halves of the picture.
fn front_of_the_bin(size: Size) -> BezPath {
    let mut front = BezPath::new();
    front.move_to((-2., RIM / 2.));
    let arc = Arc::new((size.width / 2., RIM / 2.), (size.width / 2., RIM / 2.), std::f64::consts::PI, -std::f64::consts::PI, 0.);
    front.extend(arc.append_iter(0.1));
    front.line_to((size.width + 2., size.height + 2.));
    front.line_to((-2., size.height + 2.));
    front.close_path();
    front
}

/// Head first into the bin, until only his legs show. Everything he does not want flies out.
pub(crate) fn bin(play: &Play) {
    play.perform(|play| async move {
        let y = play.with(|w| held(w.g.at.y, 180., floor(w) - w.height()));
        let size = size_of("bin");
        let (bin, _gone) = push_in(&play, "bin", "drag-bin", y).await;
        let (middle, rim, back) = play.with(|w| {
            let at = w.stage.get(bin).map_or(Point::ZERO, |n| n.at);
            let back = Node::new(Kind::Prop, size, |node, _, c| paint("bin", node.size.to_rect(), c)).placed(at.x, at.y);
            (at.x + size.width / 2., at.y + RIM / 2., w.stage.put(back, Depth::Behind, w.now))
        });
        let clicked = Rc::new(Cell::new(false));
        let click = clicked.clone();
        play.node(bin, |node| {
            node.look = Rc::new(move |node, _, c| {
                c.begin(Group::Clip(front_of_the_bin(node.size)));
                paint("bin", node.size.to_rect(), c);
                c.end();
            });
            node.tap = Some(Rc::new(move |_, _| click.set(true)));
        });
        let _emptied = play.at_the_end(move |play| play.with(|w| w.stage.fade(back, w.now + STAYS.0, STAYS.1)));
        let _safe = on_his_feet(&play);
        let ground = rim - RIM / 2. + size.height;
        let feet = move |w: &World, at: Point| at - Vec2::new(w.ahead(FEET, w.g.dir), FEET.y);
        let start = play.with(|w| w.g.at);
        // His feet end up above the rim, everything else of him below.
        jump(&play, start, move |w| feet(w, Point::new(middle, rim - 30.)), true).await;
        play.with(|w| w.take_of("clang", 4, 0.7));
        let mut looks = 0;
        let mut left = 9000.;
        while left > 0. {
            let thrown = Cell::new(0.);
            let from = play.now();
            while left > 0. && !clicked.get() {
                play.with(|w| {
                    let age = w.now - from;
                    let kick = Pose {
                        dangling: true,
                        lean: 9. * wave(age / 420.),
                        tail: -128. + 14. * wave(age / 300.),
                        ..upright("calm", [open(74., 90.); 2])
                    };
                    w.errand.as_mut().unwrap().posture = Some(kick);
                    let out = age - thrown.get() > 420.;
                    if out {
                        thrown.set(age);
                    }
                    left -= w.dt * 1000.;
                    out.then(|| (TRASH[w.rng.usize(..TRASH.len())], Vec2::new(w.between(-420., 420.), w.between(-820., -480.))))
                })
                .into_iter()
                .for_each(|(name, speed)| {
                    toss(&play, name, Point::new(middle, rim - 6.), speed, ground);
                    play.with(|w| {
                        if w.chance(0.4) {
                            w.take_of("clang", 4, 0.25);
                        } else {
                            w.sound_at("paper", 0.4);
                        }
                    });
                });
                next_frame().await;
            }
            if clicked.replace(false) || looks == 0 {
                looks += 1;
                look_out(&play, middle, rim).await;
                if left > 0. {
                    play.with(|w| {
                        w.g.hanging = true;
                        w.g.at = feet(w, Point::new(middle, rim - 30.));
                        w.errand.as_mut().unwrap().topped = None;
                    });
                }
            }
        }
        play.with(|w| {
            w.g.hanging = false;
            w.errand.as_mut().unwrap().topped = None;
        });
        let inside = play.with(|w| feet(w, Point::new(middle, rim + 40.)));
        jump(&play, inside, move |_| start, false).await;
        play.errand(|e| e.posture = None);
    });
}

// He comes up with the lid on his head and both hands on the rim.
async fn look_out(play: &Play, middle: f64, rim: f64) {
    play.with(|w| {
        w.g.hanging = false;
        let errand = w.errand.as_mut().unwrap();
        (errand.posture, errand.topped) = (Some(Pose::new(Stance::Glass, "wow")), Some("lid"));
        w.sound_at("clang-2", 0.6);
    });
    over(play, 260., |w, age| {
        let low = mix(130., 58., ease_out(part(age, 260.)));
        w.g.at = Point::new(middle - w.ahead(FEET, w.g.dir), rim + low - FEET.y);
    })
    .await;
    play.say("bins", 2000.);
    play.wait(2100.).await;
}

/// He leaps to where `to` puts him, and lands on his head if he is to dive.
async fn jump(play: &Play, from: Point, to: impl Fn(&World) -> Point, dive: bool) {
    const MS: f64 = 620.;
    play.with(|w| {
        w.sound_at("whoosh", 0.4);
        w.errand.as_mut().unwrap().posture = Some(Pose { dangling: true, ..upright("grin", [open(84., 50.), open(90., 48.)]) });
    });
    over(play, MS, |w, age| {
        let k = part(age, MS);
        let to = to(w);
        w.g.hanging = dive && k > 0.45;
        // Upside down he hangs from the same feet, a whole raccoon lower.
        let high = if dive { 150. } else { 130. };
        w.g.at = Point::new(mix(from.x, to.x, k), mix(from.y, to.y, k) - high * 4. * k * (1. - k));
    })
    .await;
    play.cue(Cue::Thump { level: 0.4 });
}

const CUPS: usize = 3;
/// The middle of the pair of cups before him, and how far each is from it.
const PAIR: f64 = 74.;
const APART: f64 = 27.;

struct Game {
    /// The middle cup is here, on the ground.
    at: Point,
    cups: [Id; CUPS],
    nut: Id,
}

impl Game {
    fn cup_at(&self, place: f64) -> Point {
        let size = size_of("cup");
        self.at + Vec2::new((place - 1.) * 2. * APART - size.width / 2., -size.height)
    }

    // Where he stands with this place and the next one before him.
    fn behind(&self, w: &World, place: f64) -> Point {
        Point::new(self.at.x + (place - 0.5) * 2. * APART - w.ahead(Point::new(PAIR, 0.), 1.), self.at.y - FEET.y)
    }
}

/// He pushes a glass of water over to whoever sits there. A click drinks it.
pub(crate) fn offer_water(play: &Play) {
    play.perform(|play| async move {
        let spot = play.with(|w| w.room(60., 0.));
        play.walk_to(spot).await;
        let glass = play.with(|w| {
            w.errand.as_mut().unwrap().steady = true;
            let node = thing("water");
            let at = w.in_front_of_him(node.size, 76.);
            let id = w.stage.put(node.placed(at.x, at.y), Depth::Before, w.now);
            w.stage.fade(id, w.now + 60_000., 1200.);
            let drink = move |play: &Play, _| {
                play.with(|w| {
                    w.sound("slurp");
                    w.stage.fade(id, w.now, 300.);
                });
            };
            w.stage.get_mut(id).unwrap().tap = Some(Rc::new(drink));
            id
        });
        let reach = |far: f64| Pose::stooped("grin", [push(84. + far, 114.), push(86. + far, 108.)]);
        play.errand(|e| e.posture = Some(reach(-6.)));
        play.wait(500.).await;
        play.sound("glass");
        let from = play.node(glass, |node| node.at.x);
        over(&play, 700., |w, age| {
            let far = 18. * ease_out(part(age, 700.));
            w.errand.as_mut().unwrap().posture = Some(reach(far - 6.));
            let dir = w.g.dir;
            if let Some((node, from)) = w.stage.get_mut(glass).zip(from) {
                node.at.x = from + dir * far;
            }
        })
        .await;
        play.errand(|e| e.posture = None);
        play.say("waterLines", 5000.);
        play.wait(1200.).await;
    });
}

/// Three cups, one nut, and a raccoon nobody should trust.
pub(crate) fn shells(play: &Play) {
    play.perform(|play| async move {
        let spot = play.with(|w| {
            w.g.dir = 1.;
            w.room(120., 60.)
        });
        play.walk_to(spot).await;
        let picked = Rc::new(Cell::new(None));
        let game = play.with(|w| {
            w.g.dir = 1.;
            w.errand.as_mut().unwrap().steady = true;
            let at = w.spot(Point::new(PAIR + APART, FEET.y + 6.));
            let size = size_of("nut");
            let nut = w.stage.put(thing("nut").placed(at.x - size.width / 2., at.y - size.height), Depth::Before, w.now);
            let mut game = Game { at, cups: [0; CUPS], nut };
            for i in 0..CUPS {
                let corner = game.cup_at(i as f64);
                let pick = picked.clone();
                let cup = thing("cup").placed(corner.x, corner.y).on_tap(move |_, _| pick.set(Some(i)));
                game.cups[i] = w.stage.put(cup, Depth::Before, w.now);
            }
            // Last in, so that the cups come down over it.
            w.stage.shift(nut, Depth::Before);
            game
        });
        let (cups, nut) = (game.cups, game.nut);
        let _packed = play.at_the_end(move |play| {
            play.with(|w| {
                cups.iter().for_each(|cup| w.stage.fade(*cup, w.now + 1500., 500.));
                // Whoever won the nut may keep it.
                if w.stage.get(nut).is_some_and(|n| !n.loose) {
                    w.stage.fade(nut, w.now + 1500., 500.);
                }
            });
        });
        hold_still(&play, upright("grin", [fist(74., 74.), fist(100., 72.)]));
        lift(&play, cups[1], 1100.).await;
        // places[i] is where cup i stands. The nut stays with the middle one.
        let mut places = [0, 1, 2];
        play.with(|w| w.stage.get_mut(nut).unwrap().alpha = 0.);
        let swaps = play.with(|w| w.rng.usize(6..=9));
        for round in 0..swaps {
            let left = play.with(|w| w.rng.usize(..CUPS - 1));
            let to = play.with(|w| game.behind(w, left as f64));
            play.errand(|e| e.pace = Some(260.));
            play.walk_to(to).await;
            swap(&play, &game, &mut places, left, (430. - 25. * round as f64).max(240.)).await;
        }
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.pace, errand.waiting) = (None, true);
            errand.posture = Some(upright("grin", [open(66., 84.), open(96., 80.)]));
        });
        picked.set(None);
        play.say("shells", 9000.);
        let until = play.now() + 12_000.;
        while picked.get().is_none() && play.now() < until {
            next_frame().await;
        }
        play.errand(|e| e.waiting = false);
        let cheats = play.with(|w| w.chance(0.3));
        let place = |cup: usize| game.cup_at(places[cup] as f64);
        let under = |w: &mut World, cup: usize| {
            let size = size_of("nut");
            let at = place(cup) + Vec2::new((size_of("cup").width - size.width) / 2., size_of("cup").height - size.height);
            if let Some(node) = w.stage.get_mut(nut) {
                (node.at, node.alpha) = (at, 1.);
            }
        };
        match picked.get() {
            Some(_) if cheats => {
                for cup in [picked.get().unwrap(), 0, 1, 2] {
                    lift(&play, cups[cup], 420.).await;
                }
                play.with(|w| {
                    let errand = w.errand.as_mut().unwrap();
                    (errand.topped, errand.posture) =
                        (Some("nut"), Some(Pose { nod: -8., ..upright("calm", [open(60., 92.), open(66., 90.)]) }));
                });
                play.say("shellsCheat", 2800.);
                play.wait(2800.).await;
            }
            Some(1) => {
                play.with(|w| under(w, 1));
                play.errand(|e| e.posture = Some(upright("wow", [open(70., 80.), open(94., 78.)])));
                lift(&play, cups[1], 900.).await;
                play.with(|w| w.stage.shift(nut, Depth::Top));
                play.node(nut, |n| (n.loose, n.cross) = (true, Some(crate::stage::Cross::Rim)));
                play.say("shellsWon", 2600.);
                play.wait(2600.).await;
            }
            other => {
                if let Some(cup) = other {
                    lift(&play, cups[cup], 700.).await;
                }
                play.with(|w| {
                    under(w, 1);
                    w.errand.as_mut().unwrap().posture = Some(upright("grin", [open(70., 70.), open(94., 68.)]));
                });
                lift(&play, cups[1], 900.).await;
                play.say(if other.is_some() { "shellsLost" } else { "shellsSlow" }, 2600.);
                play.wait(2600.).await;
            }
        }
    });
}

async fn lift(play: &Play, cup: Id, ms: f64) {
    let Some(low) = play.node(cup, |node| node.at.y) else { return };
    over(play, ms, |w, age| {
        let k = part(age, ms);
        let up = ease_out((k * 4.).min((1. - k) * 4.).min(1.));
        if let Some(node) = w.stage.get_mut(cup) {
            (node.at.y, node.turn) = (low - 46. * up, 12. * up);
        }
    })
    .await;
    play.with(|w| w.cue(Cue::Thump { level: 0.2 }));
}

async fn swap(play: &Play, game: &Game, places: &mut [usize; CUPS], left: usize, ms: f64) {
    let cup = |place: usize| places.iter().position(|p| *p == place).unwrap();
    let (a, b) = (cup(left), cup(left + 1));
    play.with(|w| w.sound("cups"));
    let middle = left as f64 + 0.5;
    over(play, ms, |w, age| {
        // Half a turn, one cup in front and one behind.
        let turn = Vec2::from_angle(std::f64::consts::PI * part(age, ms));
        for (i, way) in [(a, -1.), (b, 1.)] {
            let at = game.cup_at(middle + way * turn.x / 2.) + Vec2::new(0., -way * 9. * turn.y);
            if let Some(node) = w.stage.get_mut(game.cups[i]) {
                node.at = at;
            }
        }
        let hand = |way: f64| fist(PAIR + way * APART * turn.x, 82. - way * 9. * turn.y);
        w.errand.as_mut().unwrap().posture = Some(Pose { nod: 10., ..upright("grin", [hand(-1.), hand(1.)]) });
    })
    .await;
    places.swap(a, b);
}

/// The middle of the dial on the picture of the safe, and how large it is.
const DIAL: Point = Point::new(52.5, 63.);
const DIAL_R: f64 = 17.;
/// The dial in his frame while he listens at the door.
const LISTENS: Point = Point::new(86., 76.);

/// He turns the dial until it clicks. What is in there is hardly ever worth it.
pub(crate) fn safe(play: &Play) {
    play.perform(|play| async move {
        let y = play.with(|w| held(w.g.at.y, 90., floor(w) - w.height()));
        let (id, _gone) = push_in(&play, "safe", "drag-safe", y).await;
        let turn = Rc::new(Cell::new(0.));
        let dial = turn.clone();
        let front = play.with(|w| {
            w.stage.shift(id, Depth::Behind);
            let node = w.stage.get_mut(id).unwrap();
            node.look = Rc::new(move |node, _, c| {
                paint("safe", node.size.to_rect(), c);
                c.begin(Group::Move(Affine::rotate_about(f64::to_radians(dial.get()), DIAL)));
                c.begin(Group::Clip(Circle::new(DIAL, DIAL_R).to_path(0.1)));
                paint("safe", node.size.to_rect(), c);
                c.end();
                c.end();
            });
            node.tap = Some(Rc::new(|play, _| {
                play.with(|w| {
                    let line = w.deal_text("hushes");
                    w.whisper(line, 1500.);
                });
            }));
            let at = node.at + DIAL.to_vec2();
            Point::new(at.x - w.ahead(LISTENS, w.g.dir), at.y - LISTENS.y)
        });
        hold_still(&play, upright("sniff", [open(84., 80.), open(90., 78.)]));
        play.errand(|e| e.steady = true);
        play.walk_to(front).await;
        play.with(|w| w.sound_at("knock", 0.4));
        for (i, goal) in [140., -60., 210., 90.].into_iter().enumerate() {
            let from = turn.get();
            let ms = 620. + 5. * f64::abs(goal - from);
            let ticks = Cell::new(0.);
            over(&play, ms, |w, age| {
                let at = mix(from, goal, crate::motion::ease_in_out(part(age, ms)));
                turn.set(at);
                let rim = Vec2::from_angle((at / 3.).to_radians()) * 7.;
                let hands = [finger(LISTENS.x + rim.x * w.g.dir, LISTENS.y + rim.y), push(98., 98.)];
                w.errand.as_mut().unwrap().posture = Some(Pose { lean: 7., nod: 14., ..upright("blink", hands) });
                if (at - ticks.get()).abs() > 22. {
                    ticks.set(at);
                    w.sound_at("tap", 0.35);
                }
            })
            .await;
            let line = if i == 3 { 700. } else { 350. };
            play.wait(line).await;
        }
        play.with(|w| {
            w.sound("snap");
            let node = w.stage.get_mut(id).unwrap();
            let size = size_of("safe-open");
            node.at.x -= size.width - node.size.width;
            node.size = size;
            node.tap = None;
            node.look = Rc::new(|node, _, c| paint("safe-open", node.size.to_rect(), c));
            let errand = w.errand.as_mut().unwrap();
            errand.posture = Some(upright("wow", [open(88., 60.), open(92., 56.)]));
        });
        let inside = play.with(|w| w.stage.get(id).map_or(Point::ZERO, |n| n.at) + Vec2::new(86., 60.));
        // He steps aside for a look at it.
        let aside = play.with(|w| w.g.at - Vec2::new(w.g.dir * 58., 0.));
        play.walk_to(aside).await;
        // Paper comes last, so he finds none while there is no room for it.
        let finds = play.with(|w| if scraps::cluttered(w) { 2 } else { 4 });
        match play.with(|w| w.rng.usize(..finds)) {
            0 => cookie(&play, inside).await,
            1 => jack_in_the_box(&play, inside).await,
            2 => drawn_out(&play, scraps::meme, inside).await,
            _ => drawn_out(&play, snapshot, inside).await,
        }
    });
}

/// Draws his arm in front again over everything put down before him from here on, so it does not float before his hand.
pub(super) fn in_his_hand(play: &Play) -> Id {
    play.put(Node::new(Kind::Prop, Size::ZERO, |_, w, c| w.draw_near_arm(c)), Depth::Before)
}

async fn cookie(play: &Play, inside: Point) {
    let size = size_of("cookie");
    let hand = in_his_hand(play);
    let id = play.put(thing("cookie").placed(inside.x - size.width / 2., inside.y - size.height / 2.), Depth::Before);
    let _eaten = play.at_the_end(move |play| {
        play.remove(id);
        play.remove(hand);
    });
    play.wait(700.).await;
    let from = play.with(|w| w.stage.get(id).map_or(inside, |n| n.at));
    hold_still(play, upright("grin", [fist(84., 58.), fist(80., 62.)]));
    over(play, 400., |w, age| {
        let hand = w.beak() - size.to_vec2() / 2.;
        if let Some(node) = w.stage.get_mut(id) {
            node.at = from.lerp(hand, ease_out(part(age, 400.)));
        }
    })
    .await;
    for bite in 1..=3 {
        play.with(|w| {
            w.sound_at("peck", 0.6);
            w.errand.as_mut().unwrap().posture = Some(upright("shout", [fist(82., 52.), fist(78., 56.)]));
        });
        play.wait(160.).await;
        play.errand(|e| e.posture = Some(upright("sniff", [fist(82., 54.), fist(78., 58.)])));
        play.node(id, |node| node.scale = Vec2::new(1., 1.) * (1. - 0.3 * f64::from(bite)));
        play.wait(320.).await;
    }
    play.remove(id);
    play.say("safes", 2600.);
    play.wait(2400.).await;
}

// Paper gets larger on its way out.
async fn drawn_out(play: &Play, make: fn(&mut World) -> Node, inside: Point) {
    let id = play.with(|w| {
        let mut node = make(w);
        node.scale = Vec2::new(0.1, 0.1);
        node.at = inside - node.size.to_vec2() / 2.;
        w.stage.put(node, Depth::Before, w.now)
    });
    let _down = play.at_the_end(move |play| play.with(|w| w.put_down(id)));
    hold_still(play, upright("grin", [fist(90., 60.), fist(94., 57.)]));
    play.wait(500.).await;
    play.sound("paper");
    let goal = play.with(|w| {
        let size = w.stage.get(id).map_or(Size::ZERO, |n| n.size);
        let x = if w.g.dir > 0. { w.g.at.x - size.width + 20. } else { w.g.at.x + w.width() - 20. };
        Point::new(held(x, 8., w.size.width - size.width - 8.), held(w.g.at.y - 20., 40., w.size.height - size.height - 60.))
    });
    let from = play.with(|w| w.stage.get(id).map_or(inside, |n| n.at));
    over(play, 700., |w, age| {
        let k = ease_out(part(age, 700.));
        if let Some(node) = w.stage.get_mut(id) {
            (node.at, node.scale) = (from.lerp(goal, k), Vec2::new(1., 1.) * mix(0.1, 1., k));
        }
    })
    .await;
    play.say("safes", 2600.);
    play.wait(2400.).await;
}

/// Lady Honk sits in there, has had enough and runs off.
async fn jack_in_the_box(play: &Play, inside: Point) {
    const SITS_MS: f64 = 1300.;
    const HOP_MS: f64 = 450.;
    const SPEED: f64 = 340.;
    play.with(|w| {
        let (dir, ground) = (w.g.dir, w.g.at.y + w.height());
        let far = if dir > 0. { w.size.width - inside.x } else { inside.x } + 160.;
        let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
            let age = node.age(w.now);
            let out = ease_out(part(age - SITS_MS, HOP_MS));
            let run = (age - SITS_MS - HOP_MS).max(0.) / 1000. * SPEED;
            let scale = mix(0.42, 1., out);
            let feet = Point::new(inside.x + dir * (70. * out + run), mix(inside.y + 34., ground, out));
            let (col, row) =
                if age < SITS_MS { (if age < 500. { pose::BLINK } else { pose::HONK }, 2) } else { ((run / STRIDE * 8.) as u32 & 7, 0) };
            c.begin(Group::Move(Affine::translate(feet.to_vec2()) * Affine::scale(scale) * Affine::translate((-69., -150.))));
            draw_sprite(col, row, dir, c);
            c.end();
        };
        let mut goose = Node::new(Kind::Prop, Size::ZERO, look);
        goose.ends = Some(w.now + SITS_MS + HOP_MS + far / SPEED * 1000.);
        w.stage.put(goose, Depth::Before, w.now);
    });
    play.wait(500.).await;
    play.with(|w| w.voice_of_hers(1.));
    hold_still(play, Pose { lean: -8., ..upright("wow", [open(84., 48.), open(90., 46.)]) });
    play.wait(SITS_MS).await;
    play.with(|w| w.voice_of_hers(1.1));
    play.wait(900.).await;
    play.say("safesGoose", 2600.);
    play.wait(2400.).await;
}

#[cfg(test)]
mod tests {
    use super::super::nonsense::tests::{finish, obedient, pass, poke, start, watch};
    use super::*;
    use crate::goose::tests::{click, until};
    use crate::pranks::{of, wild_of};
    use crate::settings::Helper;
    use crate::shell::{Cue, WindowInFront};
    use crate::sound::DRAGS;
    use crate::{Effect, Goose, Input};

    fn assert_as_usual(goose: &Goose, prank: &str) {
        goose.play.with(|w| {
            let g = &w.g;
            assert!(!g.hanging && !g.hidden && g.tilt == 0., "{prank}");
            assert!(w.errand.is_none() && w.sway.is_none() && !w.captive, "{prank}");
            assert!(w.loops.values().all(|level| *level == 0.), "{prank}: {:?}", w.loops);
        });
    }

    fn all() -> impl Iterator<Item = &'static str> {
        of(Helper::Raccoon).iter().chain(wild_of(Helper::Raccoon)).copied()
    }

    /// The middle of whatever waits for a click, in the order it came.
    fn waiting(goose: &Goose) -> Vec<Point> {
        let mut found: Vec<_> = goose.play.with(|w| {
            let ready = w.stage.iter().filter(|n| n.tap.is_some());
            ready.map(|n| (n.id, n.bounds().center())).collect()
        });
        found.sort_by_key(|(id, _)| *id);
        found.into_iter().map(|(_, at)| at).collect()
    }

    fn click_on(goose: &mut Goose, i: usize) {
        let at = waiting(goose)[i];
        click(goose, at);
    }

    fn topped(goose: &Goose) -> Option<&'static str> {
        goose.play.with(|w| w.errand.as_ref().and_then(|e| e.topped))
    }

    #[test]
    fn every_prank_of_his_comes_to_an_end() {
        for prank in all() {
            let mut goose = start("raccoon", prank);
            finish(&mut goose);
            pass(&mut goose, 100.);
            assert_as_usual(&goose, prank);
        }
    }

    #[test]
    fn nothing_in_a_safe_is_in_the_words_of_the_goose() {
        let mut goose = start("raccoon", "safe");
        for _ in 0..12 {
            finish(&mut goose);
            poke(&mut goose, "safe");
        }
        goose.play.with(|w| assert!(!w.hands.contains_key("notes") && w.hands.contains_key("photosRaccoon")));
    }

    #[test]
    fn a_prank_that_is_called_off_leaves_only_what_can_be_put_away() {
        for prank in all() {
            for ms in [900., 4000., 6000., 9000.] {
                let mut goose = start("raccoon", prank);
                let end = goose.play.now() + ms;
                until(&mut goose, |goose, _| goose.play.now() >= end);
                goose.play.drop_everything();
                pass(&mut goose, 100.);
                assert_as_usual(&goose, prank);
                let end = goose.play.now() + 45_000.;
                until(&mut goose, |goose, _| goose.play.now() >= end);
                goose.play.with(|w| {
                    let stuck = w.stage.iter().filter(|n| !n.loose && n.cross.is_none()).count();
                    assert_eq!(stuck, 0, "{prank} after {ms}");
                });
            }
        }
    }

    #[test]
    fn whoever_finds_the_nut_may_keep_it_unless_he_had_it_all_along() {
        let mut endings = [0, 0];
        for round in 0..12 {
            let mut goose = obedient("raccoon", "normal");
            goose.play.with(|w| w.rng = fastrand::Rng::with_seed(round));
            poke(&mut goose, "shells");
            assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.bubble.is_some())));
            click_on(&mut goose, 1);
            let mut cheated = false;
            assert!(watch(&mut goose, |goose| {
                cheated |= topped(goose) == Some("nut");
                goose.play.with(|w| w.errand.is_none())
            }));
            let won = goose.play.with(|w| w.stage.iter().any(|n| n.loose));
            assert_ne!(won, cheated);
            endings[usize::from(cheated)] += 1;
        }
        assert!(endings.iter().all(|n| *n > 0), "{endings:?}");
    }

    #[test]
    fn the_wrong_cup_wins_nothing() {
        let mut goose = start("raccoon", "shells");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.bubble.is_some())));
        click_on(&mut goose, 0);
        finish(&mut goose);
        assert!(!goose.play.with(|w| w.stage.iter().any(|n| n.loose)));
    }

    #[test]
    fn a_knock_on_the_bin_brings_him_up_with_the_lid_on() {
        let mut goose = start("raccoon", "bin");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.hanging)));
        pass(&mut goose, 1200.);
        assert_eq!(topped(&goose), None);
        click_on(&mut goose, 0);
        pass(&mut goose, 400.);
        assert_eq!(topped(&goose), Some("lid"));
        assert!(!goose.play.with(|w| w.g.hanging));
        finish(&mut goose);
        assert_as_usual(&goose, "bin");
    }

    #[test]
    fn a_click_in_the_dark_turns_the_light_on() {
        let mut goose = start("raccoon", "torch");
        pass(&mut goose, 2500.);
        assert_eq!(waiting(&goose).len(), 1);
        click(&mut goose, Point::new(20., 20.));
        pass(&mut goose, 100.);
        assert!(waiting(&goose).is_empty());
    }

    #[test]
    fn a_click_on_his_way_through_the_dark_does_not_freeze_him() {
        let mut goose = start("raccoon", "torch");
        pass(&mut goose, 2500.);
        assert!(watch(&mut goose, |goose| goose.play.with(|w| w.g.act == Act::Walk)));
        click(&mut goose, Point::new(20., 20.));
        finish(&mut goose);
        assert_ne!(goose.play.with(|w| w.g.act), Act::Walk);
    }

    #[test]
    fn a_click_on_the_glass_drinks_it() {
        let mut goose = obedient("raccoon", "quiet");
        offer_water(&goose.play);
        finish(&mut goose);
        click_on(&mut goose, 0);
        pass(&mut goose, 500.);
        assert!(waiting(&goose).is_empty());
    }

    /// Plays a prank with a window in front and returns what sounded once and what was dragged along.
    fn heard(goose: &mut Goose) -> (Vec<String>, Vec<&'static str>) {
        let (mut clips, mut drags) = (vec![], vec![]);
        let (mut at, mut still) = (Point::ZERO, 0);
        for _ in 0..7500 {
            for effect in goose.step(16.) {
                match effect {
                    Effect::AskFront => {
                        goose.input(Input::Front(Some(WindowInFront { id: 7, place: Rect::new(700., 400., 1300., 800.) })));
                    }
                    Effect::AskScreenshot => goose.input(Input::Screenshot(false)),
                    Effect::Sound(Cue::Clip { name, .. }) => clips.push(name),
                    Effect::Sound(Cue::Loop { name, level, .. }) if level > 0. && DRAGS.contains(&name) => drags.push(name),
                    _ => {}
                }
            }
            let (now, over) = goose.play.with(|w| (w.g.at, w.errand.is_none()));
            still = if now == at { still + 1 } else { 0 };
            at = now;
            let goes_on = goose.play.with(|w| DRAGS.iter().any(|name| w.loops.get(name).is_some_and(|level| *level > 0.)));
            assert!(!goes_on || still < 3, "{drags:?} while nothing moves");
            if over {
                break;
            }
        }
        drags.dedup();
        (clips, drags)
    }

    #[test]
    fn whatever_is_dragged_sounds_like_what_it_is() {
        for (helper, prank, drag) in [
            ("raccoon", "bin", "drag-bin"),
            ("raccoon", "safe", "drag-safe"),
            ("raccoon", "windows", "drag-window"),
            ("goose", "windows", "drag-window"),
            ("booh", "windows", "drag-window"),
            ("goose", "note", "drag-paper"),
            ("raccoon", "meme", "drag-paper"),
            ("raccoon", "foam", "brushes"),
        ] {
            assert_eq!(heard(&mut start(helper, prank)).1, [drag], "{helper}: {prank}");
        }
    }

    #[test]
    fn everything_that_moves_once_has_a_sound_of_its_own() {
        for (prank, clip) in [("shells", "cups"), ("avalanche", "lid"), ("tilt", "tilt"), ("graffiti", "rattle")] {
            let (clips, drags) = heard(&mut start("raccoon", prank));
            assert!(clips.iter().any(|name| name == clip) && drags.is_empty(), "{prank}: {clips:?} {drags:?}");
        }
        for (toy, clip) in [(offer_water as fn(&Play), "glass"), (super::super::toys::cage, "cage")] {
            let mut goose = obedient("raccoon", "normal");
            toy(&goose.play);
            let (clips, drags) = heard(&mut goose);
            assert!(clips.iter().any(|name| name == clip) && drags.is_empty(), "{clips:?} {drags:?}");
        }
    }

    #[test]
    fn he_rides_on_a_window_and_drops_when_it_closes() {
        let mut goose = start("raccoon", "climb");
        let mut place = Rect::new(300., 220., 900., 600.);
        let mut open = true;
        let step = |goose: &mut Goose, place: Rect, open: bool| {
            for effect in goose.step(16.) {
                if effect == Effect::AskFront {
                    goose.input(Input::Front(open.then_some(WindowInFront { id: 7, place })));
                }
            }
            goose.play.with(|w| w.g.at + FEET.to_vec2())
        };
        let sits =
            |goose: &Goose| goose.play.with(|w| w.errand.as_ref().is_some_and(|e| e.posture.is_some_and(|p| p.dangling && p.rise == 0.5)));
        assert!((0..2000).any(|_| {
            step(&mut goose, place, open);
            sits(&goose)
        }));
        let before = step(&mut goose, place, open);
        assert_eq!(before.y, place.y0);
        place = place + Vec2::new(40., 30.);
        let after = (0..10).map(|_| step(&mut goose, place, open)).last().unwrap();
        assert_eq!(after - before, Vec2::new(40., 30.));
        open = false;
        let fallen = (0..200).map(|_| step(&mut goose, place, open)).last().unwrap();
        assert!(fallen.y > place.y0 + 100. && !sits(&goose));
    }

    #[test]
    fn he_pushes_things_in_from_outside_of_the_screen() {
        for prank in ["bin", "safe"] {
            for x in [300., 1500.] {
                let mut goose = obedient("raccoon", "normal");
                goose.play.with(|w| w.g.at.x = x);
                poke(&mut goose, prank);
                let place = |goose: &Goose| goose.play.with(|w| w.stage.iter().find(|n| n.size == size_of(prank)).map(Node::bounds));
                assert!(watch(&mut goose, |goose| place(goose).is_some()));
                let place = place(&goose).unwrap();
                assert!(place.x1 <= 0. || place.x0 >= 1920., "{prank}: {place}");
            }
        }
    }

    #[test]
    fn a_safe_adds_no_sixth_paper() {
        let mut goose = obedient("raccoon", "normal");
        for round in 0..20 {
            goose.play.with(|w| w.rng.seed(round));
            crate::pranks::start(&goose.play, "safe");
            finish(&mut goose);
        }
        assert_eq!(goose.play.with(|w| w.stage.count(Kind::Scrap)), 5);
    }

    #[test]
    fn a_sock_from_the_tub_does_not_lie_around_forever() {
        let mut goose = start("raccoon", "tub");
        finish(&mut goose);
        pass(&mut goose, 60_000.);
        assert_eq!(goose.play.with(|w| w.stage.count(Kind::Prop)), 0);
    }

    /// A note he is on his way to, to wash it.
    fn note_to_wash() -> (Goose, Id) {
        let mut goose = obedient("raccoon", "normal");
        let note = goose.play.with(|w| {
            let note = scraps::note(w).placed(1500., 300.);
            w.stage.put(note, Depth::Behind, w.now)
        });
        poke(&mut goose, "tub");
        assert!(watch(&mut goose, |goose| goose.play.with(|w| w.stage.iter().any(|n| n.size == size_of("tub")))));
        pass(&mut goose, 500.);
        (goose, note)
    }

    #[test]
    fn a_paper_that_is_gone_is_not_hung_up() {
        for carried in [false, true] {
            let (mut goose, note) = note_to_wash();
            if carried {
                assert!(watch(&mut goose, |goose| goose.play.with(|w| w.g.act == Act::Reach)));
                pass(&mut goose, 1000.);
            }
            goose.play.remove(note);
            assert!(watch(&mut goose, |goose| {
                assert!(goose.play.with(|w| w.stage.iter().all(|n| n.size != size_of("peg"))));
                goose.play.with(|w| w.errand.is_none())
            }));
        }
    }

    #[test]
    fn he_bends_down_where_the_paper_lies_by_then() {
        let (mut goose, note) = note_to_wash();
        goose.play.node(note, |n| n.at = Point::new(800., 600.));
        assert!(watch(&mut goose, |goose| goose.play.with(|w| w.g.act == Act::Reach)));
        let off = goose.play.with(|w| w.spot(crate::raccoon::REACH_LOW).x - w.stage.get(note).unwrap().bounds().center().x);
        assert!(off.abs() < 3., "{off}");
    }

    #[test]
    fn his_snoring_ends_when_he_jumps_up() {
        let mut goose = start("raccoon", "coffee");
        let snore = |goose: &Goose| goose.play.with(|w| w.loops.get("snore-raccoon").copied().unwrap_or(0.));
        assert!(watch(&mut goose, |goose| snore(goose) > 0.));
        assert!(watch(&mut goose, |goose| goose.play.with(|w| w.g.startled > 0.)));
        assert_eq!(snore(&goose), 0.);
    }
}
