//! Toys to play with and the small things that make her feel at home.

use std::cell::Cell;
use std::rc::Rc;

use kurbo::{Affine, Circle, Point, Rect, Shape, Size, Stroke, Vec2};
use peniko::{Color, Gradient};

use super::loot::{hold_still, upright};
use super::scraps;
use crate::art::{ARROW, EGG, WHITE, card, path, rgb};
use crate::canvas::{Align, Canvas, Face, Font, Group, Ink, Picture, Tint};
use crate::figure::{Act, WHOLE};
use crate::mind::held;
use crate::motion::{along, ease_in, ease_in_out, ease_out, mix, part};
use crate::raccoon::{Pose, open};
use crate::script::next_frame;
use crate::settings::Helper;
use crate::shell::Cue;
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Drag, Play, World};

const FADE_MS: f64 = 1500.;

pub(super) fn floor(w: &World) -> f64 {
    w.size.height - 60.
}

fn picture(kind: Kind, size: Size, name: &'static str) -> Node {
    Node::new(kind, size, move |node, _, c| c.picture(&Picture::of(name), WHOLE, node.size.to_rect(), Tint::None))
}

/// Something round enough to roll.
struct Roller {
    id: Id,
    speed: Rc<Cell<Vec2>>,
}

/// Lets a thing roll for as long as it exists.
fn roller(play: &Play, id: Id) -> Roller {
    let speed = Rc::new(Cell::new(Vec2::ZERO));
    let (me, rolling) = (play.clone(), speed.clone());
    play.aside(async move {
        while let Some(speed) = me.with(|w| w.roll(id, rolling.get())) {
            rolling.set(speed);
            next_frame().await;
        }
        rolling.set(Vec2::ZERO);
    });
    Roller { id, speed }
}

impl World {
    // Moves a rolling thing for one frame and says how fast it is after that, if it is still there.
    fn roll(&mut self, id: Id, speed: Vec2) -> Option<Vec2> {
        let dt = self.dt;
        let carried = self.holds(id);
        let (width, low) = (self.size.width, floor(self));
        let node = self.stage.get_mut(id)?;
        if carried {
            return Some(Vec2::ZERO);
        }
        let room = Rect::new(0., 40., width - node.size.width, low - node.size.height);
        let (at, after) = bounce(node.at + speed * dt, speed * (1. - 1.4 * dt).max(0.), room);
        node.at = at;
        node.turn += (after.x * dt / (node.size.width / 2.)).to_degrees();
        // Only an impact of more than 80 pixels per second can be heard.
        if after.x * speed.x < 0. && after.x.abs() > 80. * SPRING {
            self.cue(Cue::Thump { level: 0.4 });
        }
        Some(after)
    }
}

/// What is left of the speed after a wall.
const SPRING: f64 = 0.7;

/// Keeps a corner inside its room and turns the speed around where it hits a wall.
fn bounce(at: Point, speed: Vec2, room: Rect) -> (Point, Vec2) {
    let wall = |v: f64, speed: f64, lo: f64, hi: f64| if v < lo || v > hi { (held(v, lo, hi), -speed * SPRING) } else { (v, speed) };
    let (x, right) = wall(at.x, speed.x, room.x0, room.x1);
    let (y, down) = wall(at.y, speed.y, room.y0, room.y1);
    (Point::new(x, y), Vec2::new(right, down))
}

impl World {
    pub(super) fn holds(&self, thing: Id) -> bool {
        matches!(self.drag, Some(Drag::Thing { id, .. }) if id == thing)
    }

    fn beside(&self, thing: Id) -> Option<Point> {
        let place = self.stage.get(thing)?.bounds();
        let x = if place.x0 > self.g.at.x { place.x0 - self.width() + 20. } else { place.x1 - 20. };
        Some(Point::new(x, held(place.y1 - self.height() + 6., 20., floor(self) - self.height())))
    }

    /// Where she stands to kick a thing towards the middle of the screen, and which way it goes from there.
    fn behind(&self, thing: Id) -> Option<(Point, f64)> {
        let place = self.stage.get(thing)?.bounds();
        let dir = if place.center().x < self.size.width / 2. { 1. } else { -1. };
        // Her front foot reaches about 100 pixels into the frame, so she stops just short of the ball.
        let x = if dir > 0. { place.x0 - 96. } else { place.x1 - 20. };
        Some((Point::new(x, held(place.y1 - self.height() + 10., 20., floor(self) - self.height())), dir))
    }
}

/// She kicks a rolling thing a few times, always towards the middle of the screen. Says whether it is still there.
async fn kick_about(play: &Play, toy: &Roller, kicks: u32) -> bool {
    for _ in 0..kicks {
        while toy.speed.get().hypot() >= 25. {
            play.wait(150.).await;
        }
        // Somebody may carry it around while she is on her way.
        let dir = loop {
            let Some((spot, dir)) = play.with(|w| w.behind(toy.id)) else { return false };
            if play.with(|w| w.g.at.distance(spot) < 2. && !w.holds(toy.id)) {
                break dir;
            }
            play.with(|w| w.g.target = Some(spot));
            next_frame().await;
        };
        play.with(|w| {
            w.g.target = None;
            w.g.dir = dir;
        });
        let his = play.with(|w| w.who == Some(Helper::Raccoon));
        if his {
            // He draws back before he kicks.
            hold_still(play, Pose { lean: 8., ..upright("grin", [open(34., 86.), open(86., 66.)]) });
            play.wait(330.).await;
            hold_still(play, Pose::kicking("shout", [open(84., 60.), open(26., 74.)]));
            play.wait(80.).await;
        }
        play.with(|w| {
            w.act(Act::Honk, Some(350.));
            toy.speed.set(Vec2::new(dir * w.between(480., 780.), w.between(-180., 180.)));
            w.cue(Cue::Thump { level: 1. });
        });
        play.wait(450.).await;
        if his {
            play.errand(|e| e.posture = None);
        }
    }
    play.with(|w| w.stage.get(toy.id).is_some())
}

pub(crate) fn ball(play: &Play) {
    play.perform(|play| async move {
        let (id, side) = play.with(|w| {
            let side = w.near_side();
            let x = if side < 0. { -60. } else { w.size.width };
            let y = held(w.g.at.y + w.height() - 60., 60., floor(w) - 60.);
            let ball = picture(Kind::Ball, Size::new(56., 56.), "props/ball").litter().placed(x, y);
            (w.stage.put(ball, Depth::Behind, w.now), side)
        });
        let _later = play.at_the_end(move |play| play.with(|w| w.stage.fade(id, w.now + 60_000., FADE_MS)));
        let toy = roller(&play, id);
        toy.speed.set(Vec2::new(-side * 560., 0.));
        play.wait(900.).await;
        if kick_about(&play, &toy, 4).await {
            play.say("balls", 2400.);
        }
    });
}

pub(crate) fn eggball(play: &Play) {
    play.perform(|play| async move {
        let egg = match play.with(|w| w.stage.find(Kind::Egg)) {
            Some(egg) => egg,
            None => lay(&play).await,
        };
        let toy = roller(&play, egg);
        if kick_about(&play, &toy, 3).await {
            play.say("eggballs", 2400.);
        }
    });
}

async fn lay(play: &Play) -> Id {
    play.act(Act::Lay, Some(1100.));
    play.wait(1100.).await;
    let id = play.with(|w| {
        let at = (w.across(w.width() * 0.25), w.g.at.y + w.height() - 36.);
        let egg = Node::new(Kind::Egg, Size::new(27., 34.), |node, w, c| node.pop(w, c, |c| EGG.paint(node.size.to_rect(), c)));
        w.sound("egg");
        w.stage.put(egg.litter().on_tap(|_, _| {}).placed(at.0, at.1), Depth::Behind, w.now)
    });
    play.wait(600.).await;
    id
}

pub(crate) fn duck(play: &Play) {
    if let Some(duck) = play.with(|w| w.stage.find(Kind::Duck)) {
        return play.perform(move |play| async move {
            if let Some(spot) = play.with(|w| w.beside(duck)) {
                play.walk_to(spot).await;
                scraps::let_go(&play, duck);
            }
        });
    }
    scraps::fetch(play, true, |_| picture(Kind::Duck, Size::new(60., 60.), "props/duck").litter());
}

/// Squeezing her duck is asking for trouble.
pub(crate) fn jealous(play: &Play, duck: Id) {
    play.sound("duck");
    let Some(spot) = play.with(|w| w.beside(duck).filter(|_| w.is_goose())) else { return };
    play.perform(move |play| async move {
        play.errand(|e| e.pace = Some(260.));
        play.walk_to(spot).await;
        play.with(|w| {
            if let Some(place) = w.stage.get(duck).map(Node::bounds) {
                w.g.dir = if place.x0 > w.g.at.x { 1. } else { -1. };
            }
            w.sound("hiss");
            w.act(Act::Honk, Some(900.));
            let line = w.deal_text("jealous");
            w.whisper(line, 2400.);
        });
        play.wait(2400.).await;
    });
}

pub(crate) fn puddle(play: &Play) {
    play.perform(|play| async move {
        let (pool, water) = play.with(|w| {
            let size = Size::new(260., 116.);
            let x = w.middle() - w.near_side() * w.between(120., 220.) - size.width / 2.;
            let y = w.g.at.y + w.height() - size.height / 2. + w.between(-30., 30.);
            let at = Point::new(held(x, 20., w.size.width - size.width - 20.), held(y, 140., floor(w) - size.height));
            let pool = Node::new(Kind::Prop, size, spill).placed(at.x, at.y);
            (w.stage.put(pool, Depth::Behind, w.now), Rect::from_origin_size(at, size))
        });
        let _dry = play.at_the_end(move |play| {
            play.with(|w| {
                w.g.swimming = false;
                w.rouse(Act::Shake);
                w.stage.fade(pool, w.now + 3000., 2000.);
            });
        });
        play.wait(700.).await;
        let (near, far, line) = play.with(|w| {
            let line = water.y0 + water.height() * 0.55 - w.height() + 8.;
            let (left, right) = (water.x0 - 30., water.x1 - w.width());
            if w.g.at.x < water.x0 { (left, right - 10., line) } else { (right + 10., left, line) }
        });
        play.walk(near, line).await;
        swim(&play, true);
        play.walk(far, line).await;
        play.walk((near + far) / 2., line).await;
        swim(&play, false);
        let ashore = play.with(|w| Point::new(w.g.at.x + w.g.dir * 40., water.y1 + 10. - w.height()));
        play.walk_to(ashore).await;
        play.with(|w| {
            w.act(Act::Shake, None);
            w.sound_at("wings", 0.6);
            (0..14).for_each(|_| w.sprinkle());
        });
        play.wait(1500.).await;
        play.act(Act::Idle, None);
        play.say("puddles", 2400.);
    });
}

fn spill(node: &Node, w: &World, c: &mut dyn Canvas) {
    let k = ease_out(part(node.age(w.now), 600.));
    c.begin(Group::Move(Affine::scale_about(mix(0.2, 1., k), node.size.to_rect().center())));
    c.begin(Group::Fade(k));
    c.picture(&Picture::of("props/puddle"), WHOLE, node.size.to_rect(), Tint::None);
    c.end();
    c.end();
}

fn swim(play: &Play, on: bool) {
    play.with(|w| {
        w.g.swimming = on;
        w.errand.as_mut().unwrap().pace = on.then_some(45.);
        w.cue(Cue::Splash);
    });
}

impl World {
    // Ends an act that would go on forever, unless she is up to something else by then.
    fn rouse(&mut self, from: Act) {
        if self.g.act == from {
            self.act(Act::Idle, None);
        }
    }

    // A drop of water flies out of her feathers.
    fn sprinkle(&mut self) {
        const MS: f64 = 900.;
        let (fly, rise) = (self.between(-70., 70.), self.between(-70., -20.));
        let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
            let k = part(node.age(w.now), MS);
            let x = along(&[(0., 0.), (0.5, fly), (1., fly * 1.6)], k, ease_out);
            let y = along(&[(0., 0.), (0.5, rise), (1., 50.)], k, ease_out);
            c.begin(Group::Move(Affine::translate((x, y))));
            c.begin(Group::Fade(1. - ease_out(k)));
            c.fill(&path("M0 5.4A3.5 5.4 0 0 1 7 5.4A3.5 3.6 0 0 1 0 5.4Z"), &rgb(0x8ccbe8).into());
            c.end();
            c.end();
        };
        let x = self.between(30., 110.);
        let y = self.between(30., 100.);
        let mut drop = Node::new(Kind::Prop, Size::new(7., 9.), look).placed(self.across(x), self.g.at.y + y);
        drop.ends = Some(self.now + MS);
        self.stage.put(drop, Depth::Top, self.now);
    }
}

/// She sits on the pointer until it hatches, and the little one runs off as fast as it can.
pub(crate) fn brood(play: &Play) {
    play.perform(|play| async move {
        let nest = play.with(|w| Point::new(held(w.pointer.x, 70., w.size.width - 70.), held(w.pointer.y, 130., floor(w) - 10.)));
        play.walk(nest.x - 60., nest.y - 122.).await;
        let hearts = play.with(|w| {
            w.errand.as_mut().unwrap().brooding = true;
            w.act(Act::Sleep, None);
            let hearts = Node::new(Kind::Prop, Size::new(12., 20.), hearts).placed(nest.x, nest.y - 120.);
            w.stage.put(hearts, Depth::Top, w.now)
        });
        let sitting = play.at_the_end(move |play| {
            play.with(|w| {
                w.stage.remove(hearts);
                w.errand.as_mut().unwrap().brooding = false;
                w.rouse(Act::Sleep);
            });
        });
        play.wait(6500.).await;
        drop(sitting);
        play.with(|w| {
            w.startle();
            let run = if nest.x < w.size.width / 2. { -w.size.width } else { w.size.width };
            let mut chick = hatchling(run).placed(nest.x - 14., nest.y - 20.);
            chick.ends = Some(w.now + HATCH_MS + RUN_MS);
            w.stage.put(chick, Depth::Top, w.now);
        });
        play.wait(1200.).await;
        play.say("broods", 2600.);
        play.wait(1200.).await;
    });
}

fn hearts(node: &Node, w: &World, c: &mut dyn Canvas) {
    let heart = path("M6 16.5C1.5 13 .3 10.9 .3 8.7A3 3 0 0 1 6 7.6A3 3 0 0 1 11.7 8.7C11.7 10.9 10.5 13 6 16.5Z");
    for (left, delay) in [(0., 0.), (-20., 800.), (16., 1600.)] {
        let age = node.age(w.now) - delay;
        if age < 0. {
            continue;
        }
        let k = age % 2400. / 2400.;
        c.begin(Group::Move(Affine::translate(Vec2::new(left, 0.) + Vec2::new(44., -84.) * ease_out(k))));
        c.begin(Group::Fade(along(&[(0., 0.), (0.2, 1.), (1., 0.)], k, ease_out)));
        c.stroke(&heart, &WHITE.into(), &Stroke::new(2.));
        c.fill(&heart, &rgb(0xe5566b).into());
        c.end();
        c.end();
    }
}

/// How long the egg wobbles before the little one is out, and how long that takes to run off.
const HATCH_MS: f64 = 600.;
const RUN_MS: f64 = 2600.;

// An egg that breaks open, and a small pointer that jumps out and runs this far.
fn hatchling(run: f64) -> Node {
    let size = Size::new(28., 28. * 56. / 44.);
    Node::new(Kind::Prop, size, move |node, w, c| {
        let age = node.age(w.now);
        let k = part(age, 700.);
        let turn = along(&[(0., 0.), (0.3, -12.), (0.6, 12.), (1., 0.)], k, ease_in_out);
        c.begin(Group::Move(Affine::rotate_about(turn.to_radians(), size.to_rect().center())));
        let broken = k >= 0.5;
        if broken {
            let rim = path("M0 .45 .2 .38 .4 .5 .6 .36 .8 .48 1 .4V1H0Z");
            c.begin(Group::Clip(Affine::scale_non_uniform(size.width, size.height) * rim));
        }
        EGG.paint(size.to_rect(), c);
        if broken {
            c.end();
        }
        c.end();
        if age >= HATCH_MS {
            let k = part(age - HATCH_MS, RUN_MS);
            let x = along(&[(0., 0.), (0.2, 0.), (1., run)], k, ease_in);
            let y = along(&[(0., 6.), (0.2, -18.), (1., -10.)], k, ease_in);
            ARROW.paint(Rect::from_origin_size((6. + x, 4. + y), (14., 19.6)), c);
        }
    })
}

pub(crate) fn newspaper(play: &Play) {
    scraps::fetch(play, false, front_page);
}

fn front_page(w: &mut World) -> Node {
    const INK: Color = rgb(0x35322a);
    const WIDE: f64 = 258.;
    let story = w.deal("headlines");
    let part = |i: usize| story.get(i).cloned().unwrap_or_default();
    let name = w.block(w.text("masthead"), Font::new(Face::Serif, 22., 800, 1.), WIDE, Align::Middle);
    let headline = w.block(part(0), Font::new(Face::Serif, 20., 800, 1.15), WIDE, Align::Start);
    let line = w.block(part(1), Font::new(Face::Serif, 14., 400, 1.35), WIDE, Align::Start);
    let rule = 14. + name.size.height + 6.;
    let top = rule + 3. + 8.;
    let below = top + headline.size.height + 6.;
    let size = Size::new(290., (below + line.size.height + 16.).max(150.));
    let look = move |node: &Node, _: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., rgb(0xf2efe6), c);
        c.text(&name, Point::new((node.size.width - name.size.width) / 2., 14.), &Ink::plain(INK));
        for y in [rule, rule + 2.] {
            c.fill(&Rect::new(16., y, 16. + WIDE, y + 1.).to_path(0.1), &INK.into());
        }
        c.text(&headline, Point::new(16., top), &Ink::plain(INK));
        c.text(&line, Point::new(16., below), &Ink::plain(rgb(0x5a554a)));
    };
    Node::new(Kind::Scrap, size, look).litter()
}

/// Bread crumbs around the pointer. She eats every one of them and is in no mood for nonsense afterwards.
pub(crate) fn crumbs(play: &Play) {
    let mut left = play.with(|w| {
        let middle = Point::new(held(w.pointer.x, 80., w.size.width - 80.), held(w.pointer.y, 140., floor(w) - 20.));
        w.sound_at("paper", 0.4);
        (0..7).map(|_| w.scatter(middle)).collect::<Vec<_>>()
    });
    if play.with(|w| w.is_booh()) {
        return play.with(|w| left.iter().for_each(|(id, _)| w.stage.fade(*id, w.now + 20_000., FADE_MS)));
    }
    play.perform(|play| async move {
        let all = left.clone();
        let _full = play.at_the_end(move |play| {
            play.with(|w| {
                all.iter().for_each(|(id, _)| w.stage.remove(*id));
                w.g.pause = 60_000.;
            });
        });
        loop {
            let low = play.with(|w| w.reach_low());
            let beak = play.with(|w| w.g.at) + low.to_vec2();
            let nearest = (0..left.len()).min_by(|a, b| left[*a].1.distance(beak).total_cmp(&left[*b].1.distance(beak)));
            let Some(nearest) = nearest else { break };
            let (id, at) = left.swap_remove(nearest);
            let (spot, dir) = play.with(|w| {
                let dir = if at.x > w.middle() { 1. } else { -1. };
                (Point::new(at.x - w.ahead(low, dir), at.y - low.y), dir)
            });
            play.walk_to(spot).await;
            play.with(|w| {
                w.g.dir = dir;
                w.act(Act::Reach, Some(520.));
            });
            play.wait(300.).await;
            play.remove(id);
            play.wait(250.).await;
        }
        play.say("crumbs", 2400.);
    });
}

impl World {
    // Drops a crumb somewhere around a point, and says where it lies.
    fn scatter(&mut self, middle: Point) -> (Id, Point) {
        let x = held(middle.x + self.between(-140., 140.), 20., self.size.width - 20.);
        let y = held(middle.y + self.between(-50., 50.), 120., floor(self) - 10.);
        let mut crumb = Node::new(Kind::Prop, Size::new(11., 8.), |_, _, c| {
            let crust = Gradient::new_linear((0.75, -0.75), (10.25, 8.75)).with_stops([rgb(0xe7b56a), rgb(0xb27a3a)]);
            c.fill(&path("M1.1 2.4 4.95 0 11 2 9.35 6.8 3.85 8 0 5.6Z"), &crust.into());
        })
        .placed(x - 5., y - 4.);
        crumb.turn = self.between(0., 360.);
        let scale = self.between(0.7, 1.3);
        crumb.scale = Vec2::new(scale, scale);
        (self.stage.put(crumb, Depth::Top, self.now), Point::new(x, y))
    }
}

const LASER_MS: f64 = 20_000.;

/// A red dot sits on the pointer, and nobody can resist that.
pub(crate) fn laser(play: &Play) {
    play.perform(|play| async move {
        let dot = play.with(|w| {
            w.errand.as_mut().unwrap().pace = Some(if w.is_booh() { 300. } else { 340. });
            w.stage.put(Node::new(Kind::Prop, Size::new(10., 10.), red_dot), Depth::Top, w.now)
        });
        let _off = play.at_the_end(move |play| play.remove(dot));
        let until = play.now() + LASER_MS;
        while play.now() < until {
            if play.with(|w| w.go_for_the_dot(dot)) {
                play.wait(450.).await;
            }
            play.wait(90.).await;
        }
        play.with(|w| w.g.target = None);
        play.say("lasers", 2400.);
    });
}

impl World {
    // Says whether she has just snapped at it.
    fn go_for_the_dot(&mut self, dot: Id) -> bool {
        if let Some(dot) = self.stage.get_mut(dot) {
            dot.at = self.pointer - Vec2::new(5., 5.);
        }
        self.face(self.pointer.x);
        // His hands are somewhere else with every step, so he goes by where they close.
        let way = self.pointer - if self.is_booh() { self.beak() } else { self.spot(self.reach()) };
        if way.hypot() >= 18. {
            let to = self.g.at + way;
            let x = held(to.x, -20., self.size.width - self.width() + 20.);
            self.g.target = Some(Point::new(x, held(to.y, 0., floor(self) - self.height() + 30.)));
            return false;
        }
        self.g.target = None;
        if self.is_booh() {
            self.act(Act::Giggle, Some(400.));
        } else {
            self.act(Act::Snap, Some(400.));
            self.sound_at("snap", 0.7);
        }
        true
    }
}

fn red_dot(node: &Node, _: &World, c: &mut dyn Canvas) {
    let (dot, glow) = (node.size.to_rect(), rgb(0xff2828));
    c.shadow(dot.inflate(6., 6.), 11., 18., glow.with_alpha(0.3));
    c.shadow(dot.inflate(3., 3.), 8., 6., glow.with_alpha(0.65));
    c.fill(&Circle::new(dot.center(), 5.).to_path(0.1), &rgb(0xff2a2a).into());
}

const CAGE_MS: f64 = 60_000.;

/// She sits behind bars until somebody clicks on them.
pub(crate) fn cage(play: &Play) {
    play.perform(|play| async move {
        let free = Rc::new(Cell::new(false));
        let bars = play.with(|w| {
            w.step_in();
            let at = Point::new(w.art_left() + w.width() * 0.45 - 100., w.g.at.y + 145. - 273.);
            w.g.target = None;
            w.sound("cage");
            // Her feet stand on the floor of the cage, so that and the back bars go behind her.
            [("props/cage-back", Depth::Behind), ("props/cage-front", Depth::Top)].map(|(name, depth)| {
                let free = free.clone();
                let part = picture(Kind::Prop, Size::new(200., 317.), name).placed(at.x, at.y).on_tap(move |_, _| free.set(true));
                w.stage.put(part, depth, w.now)
            })
        });
        let locked = play.at_the_end(move |play| bars.into_iter().for_each(|id| play.remove(id)));
        play.wait(500.).await;
        play.say("cages", 2600.);
        let until = play.now() + CAGE_MS;
        while !free.get() && play.now() < until {
            let sulk = play.with(|w| w.now + w.between(5000., 8000.));
            while !free.get() && play.now() < sulk {
                next_frame().await;
            }
            if free.get() {
                break;
            }
            play.with(|w| {
                // She turns her back on whoever locked her in.
                w.g.dir = w.near_side();
                if w.chance(0.5) {
                    w.honk();
                } else {
                    let line = w.deal_text("cages");
                    w.shout(line, 2400.);
                }
            });
        }
        drop(locked);
        play.with(World::startle);
        play.say("freed", 2400.);
        play.wait(1500.).await;
    });
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;
    use crate::goose::tests::{Paper, click, goose, middle, until};
    use crate::shell::{Cursor, Effect, Input, Look, MenuAct};
    use crate::{Goose, Helper, pranks};

    // Nothing else comes to her mind in between.
    fn alone(helper: &str) -> Goose {
        let none: HashMap<_, _> = Helper::ALL.into_iter().flat_map(pranks::of).map(|id| (*id, false)).collect();
        goose(json!({ "helper": helper, "pranks": none }))
    }

    fn poked(prank: &str) -> Goose {
        let mut goose = alone("goose");
        goose.input(Input::Poke(format!("prank:{prank}")));
        goose
    }

    fn given(helper: &str, toy: MenuAct) -> Goose {
        let mut goose = alone(helper);
        goose.input(Input::Menu(toy));
        goose
    }

    fn busy(goose: &Goose) -> bool {
        goose.play.with(|w| w.errand.is_some())
    }

    fn count(goose: &Goose, kind: Kind) -> usize {
        goose.play.with(|w| w.stage.count(kind))
    }

    fn find(goose: &Goose, kind: Kind) -> Id {
        goose.play.with(|w| w.stage.find(kind)).unwrap()
    }

    fn act(goose: &Goose) -> Act {
        goose.play.with(|w| w.g.act)
    }

    fn pass(goose: &mut Goose, ms: f64) {
        (0..(ms / 16.) as usize).for_each(|_| drop(goose.step(16.)));
    }

    /// Plays on to the end of the prank, draws every frame of it and collects the clips.
    fn finish(goose: &mut Goose) -> Vec<String> {
        let mut heard = vec![];
        assert!(until(goose, |goose, effects| {
            heard.extend(effects.iter().filter_map(|effect| match effect {
                Effect::Sound(Cue::Clip { name, .. }) => Some(name.clone()),
                _ => None,
            }));
            let mut paper = Paper::default();
            goose.draw(&mut paper);
            assert_eq!(paper.open, 0);
            !busy(goose)
        }));
        heard
    }

    // A film starts and ends, which stops whatever she is up to.
    fn interrupt(goose: &mut Goose) {
        goose.input(Input::FullScreen(true));
        goose.input(Input::FullScreen(false));
        assert!(!busy(goose));
    }

    #[test]
    fn a_wall_turns_a_rolling_thing_around() {
        let room = Rect::new(0., 40., 100., 90.);
        assert_eq!(bounce(Point::new(-5., 50.), Vec2::new(-100., 10.), room), (Point::new(0., 50.), Vec2::new(70., 10.)));
        assert_eq!(bounce(Point::new(50., 95.), Vec2::new(10., 100.), room), (Point::new(50., 90.), Vec2::new(10., -70.)));
        assert_eq!(bounce(Point::new(50., 60.), Vec2::new(10., 100.), room), (Point::new(50., 60.), Vec2::new(10., 100.)));
    }

    #[test]
    fn the_ball_lies_around_for_a_minute_after_the_game() {
        let mut goose = poked("ball");
        goose.step(16.);
        let ball = find(&goose, Kind::Ball);
        finish(&mut goose);
        pass(&mut goose, 59_000.);
        let there = |goose: &Goose| goose.play.with(|w| w.stage.get(ball).is_some());
        assert!(there(&goose));
        pass(&mut goose, 3000.);
        assert!(!there(&goose));
    }

    #[test]
    fn the_ball_stays_on_the_screen() {
        let mut goose = poked("ball");
        until(&mut goose, |goose, _| {
            let place = goose.play.with(|w| w.stage.get(w.stage.find(Kind::Ball).unwrap()).unwrap().bounds());
            assert!(place.x0 >= 0. && place.x1 <= 1920. && place.y0 >= 40. && place.y1 <= 1020., "{place}");
            !busy(goose)
        });
    }

    #[test]
    fn the_game_is_over_when_somebody_takes_the_ball_away() {
        let mut goose = poked("ball");
        pass(&mut goose, 300.);
        goose.input(Input::Menu(MenuAct::Tidy));
        assert_eq!(count(&goose, Kind::Ball), 0);
        finish(&mut goose);
        assert!(goose.play.with(|w| w.bubble.is_none()));
    }

    #[test]
    fn she_follows_a_ball_that_is_carried_away_and_kicks_it_where_it_is_dropped() {
        let mut goose = alone("goose");
        // Far enough from the edge that the ball does not come to rest behind her.
        goose.play.with(|w| w.g.at = Point::new(700., 500.));
        goose.input(Input::Poke("prank:ball".into()));
        pass(&mut goose, 1000.);
        let ball = find(&goose, Kind::Ball);
        let place = |goose: &Goose| goose.play.with(|w| w.stage.get(ball).unwrap().bounds());
        let kicked = |effects: &[Effect]| effects.iter().any(|effect| matches!(effect, Effect::Sound(Cue::Thump { level: 1. })));
        goose.input(Input::Press(place(&goose).center()));
        assert!(goose.play.with(|w| w.holds(ball)));
        for to in [Point::new(300., 300.), Point::new(1500., 900.)] {
            goose.input(Input::Pointer(to, Look::Arrow));
            (0..600).for_each(|_| assert!(!kicked(&goose.step(16.))));
        }
        goose.input(Input::Release(Point::new(1500., 900.)));
        assert!(until(&mut goose, |_, effects| kicked(effects)));
        let (feet, ball) = (goose.play.with(|w| w.g.at.y + w.height()), place(&goose));
        assert!((feet - ball.y1).abs() < 30., "{feet} {ball}");
        assert!(goose.play.with(|w| (w.middle() - ball.center().x).abs()) < 130.);
    }

    #[test]
    fn a_ball_in_the_hand_does_not_roll_away() {
        let mut goose = poked("ball");
        pass(&mut goose, 300.);
        let ball = find(&goose, Kind::Ball);
        let place = |goose: &Goose| goose.play.with(|w| w.stage.get(ball).unwrap().bounds().center());
        let at = place(&goose);
        goose.input(Input::Press(at));
        goose.input(Input::Pointer(Point::new(900., 500.), Look::Arrow));
        pass(&mut goose, 200.);
        assert!(place(&goose).distance(Point::new(900., 500.)) < 1.);
    }

    #[test]
    fn she_lays_an_egg_to_kick_unless_there_is_one() {
        let mut goose = poked("eggball");
        assert!(finish(&mut goose).contains(&"egg".into()));
        let egg = find(&goose, Kind::Egg);
        goose.input(Input::Poke("prank:eggball".into()));
        assert!(!finish(&mut goose).contains(&"egg".into()));
        assert_eq!((count(&goose, Kind::Egg), find(&goose, Kind::Egg)), (1, egg));
    }

    #[test]
    fn an_interrupted_egg_stays_where_it_is() {
        let mut goose = poked("eggball");
        assert!(until(&mut goose, |goose, _| count(goose, Kind::Egg) == 1));
        interrupt(&mut goose);
        pass(&mut goose, 5000.);
        assert_eq!(count(&goose, Kind::Egg), 1);
    }

    #[test]
    fn she_fights_for_her_duck() {
        let mut goose = poked("duck");
        finish(&mut goose);
        let at = goose.play.with(|w| w.stage.get(w.stage.find(Kind::Duck).unwrap()).unwrap().bounds().center());
        // She may stand in front of it, and then the click would be hers.
        goose.play.with(|w| w.g.at.x = if at.x < 900. { 1500. } else { 100. });
        goose.input(Input::Press(at));
        assert!(busy(&goose));
        goose.input(Input::Release(at));
        let heard = finish(&mut goose);
        assert!(heard.contains(&"duck".into()) && heard.contains(&"hiss".into()));
        assert_eq!(count(&goose, Kind::Duck), 1);
    }

    #[test]
    fn the_duck_in_her_beak_cannot_be_squeezed() {
        let mut goose = poked("duck");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.errand.as_ref().unwrap().held.is_some() && w.middle() > 200.)));
        let duck = find(&goose, Kind::Duck);
        let at = goose.play.with(|w| w.stage.get(duck).unwrap().bounds().center());
        goose.input(Input::Press(at));
        let squeezed = |e: &Effect| matches!(e, Effect::Sound(Cue::Clip { name, .. }) if name == "duck");
        assert!(!goose.step(16.).iter().any(squeezed));
        interrupt(&mut goose);
        assert_eq!(find(&goose, Kind::Duck), duck);
    }

    #[test]
    fn she_brings_the_newspaper() {
        let mut goose = poked("newspaper");
        finish(&mut goose);
        let size = goose.play.with(|w| w.stage.get(w.stage.find(Kind::Scrap).unwrap()).unwrap().size);
        assert_eq!(size.width, 290.);
        goose.input(Input::Poke("prank:newspaper".into()));
        assert!(until(&mut goose, |goose, _| count(goose, Kind::Scrap) == 2));
        interrupt(&mut goose);
        assert_eq!(count(&goose, Kind::Scrap), 2);
    }

    #[test]
    fn the_puddle_dries_up_after_her_swim() {
        let mut goose = poked("puddle");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.swimming)));
        let heard = finish(&mut goose);
        assert!(heard.contains(&"wings".into()) && !goose.play.with(|w| w.g.swimming));
        pass(&mut goose, 5100.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn she_comes_out_of_the_water_when_something_interrupts_her() {
        let mut goose = poked("puddle");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.swimming)));
        interrupt(&mut goose);
        assert!(!goose.play.with(|w| w.g.swimming));
        pass(&mut goose, 5100.);
        assert_eq!(count(&goose, Kind::Prop), 0);

        goose.input(Input::Poke("prank:puddle".into()));
        assert!(until(&mut goose, |goose, _| act(goose) == Act::Shake));
        interrupt(&mut goose);
        assert_eq!(act(&goose), Act::Idle);
    }

    #[test]
    fn a_little_one_hatches_and_runs_off() {
        let mut goose = poked("brood");
        assert!(until(&mut goose, |goose, _| act(goose) == Act::Sleep));
        let at = middle(&goose);
        goose.input(Input::Pointer(at, Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Arrow);
        finish(&mut goose);
        assert_eq!(goose.cursor(), Cursor::Grab);
        assert_eq!(count(&goose, Kind::Prop), 1);
        pass(&mut goose, 1000.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn she_gets_up_from_the_nest_when_something_interrupts_her() {
        let mut goose = poked("brood");
        assert!(until(&mut goose, |goose, _| act(goose) == Act::Sleep));
        interrupt(&mut goose);
        assert_eq!((act(&goose), count(&goose, Kind::Prop)), (Act::Idle, 0));
    }

    #[test]
    fn she_eats_every_crumb_and_is_content_for_a_while() {
        let mut goose = given("goose", MenuAct::Crumbs);
        assert_eq!(count(&goose, Kind::Prop), 7);
        let heard = finish(&mut goose);
        assert_eq!(heard.iter().filter(|name| *name == "peck").count(), 7);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert!(goose.play.with(|w| w.g.pause) > 59_000.);
    }

    #[test]
    fn no_crumbs_are_left_when_something_interrupts_her() {
        let mut goose = given("goose", MenuAct::Crumbs);
        assert!(until(&mut goose, |goose, _| count(goose, Kind::Prop) == 5));
        interrupt(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn she_snaps_at_the_laser_wherever_it_goes() {
        for (helper, caught) in [("goose", Act::Snap), ("booh", Act::Giggle)] {
            let mut goose = given(helper, MenuAct::Laser);
            for dot in [Point::new(700., 700.), Point::new(1500., 300.)] {
                goose.input(Input::Pointer(dot, Look::Arrow));
                let near = |goose: &Goose| goose.play.with(|w| w.beak().distance(dot) < 60.);
                assert!(until(&mut goose, |goose, _| act(goose) == caught && near(goose)));
            }
            assert_eq!(count(&goose, Kind::Prop), 1);
            finish(&mut goose);
            assert_eq!(count(&goose, Kind::Prop), 0);
        }
    }

    #[test]
    fn the_laser_goes_out_when_something_interrupts_her() {
        let mut goose = given("goose", MenuAct::Laser);
        pass(&mut goose, 1000.);
        interrupt(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert!(goose.play.with(|w| w.g.target.is_none()));
    }

    #[test]
    fn a_click_on_the_bars_lets_her_out() {
        for helper in ["goose", "booh"] {
            let mut goose = given(helper, MenuAct::Cage);
            pass(&mut goose, 1000.);
            assert_eq!(count(&goose, Kind::Prop), 2);
            let at = middle(&goose);
            goose.input(Input::Pointer(at, Look::Arrow));
            assert_eq!(goose.cursor(), Cursor::Hand);
            click(&mut goose, at);
            assert!(goose.panel().is_none());
            pass(&mut goose, 50.);
            assert_eq!(count(&goose, Kind::Prop), 0);
            finish(&mut goose);
        }
    }

    #[test]
    fn the_cage_opens_by_itself_after_a_minute() {
        let mut goose = given("goose", MenuAct::Cage);
        let locked = goose.play.now();
        finish(&mut goose);
        assert!((60_000. ..71_000.).contains(&(goose.play.now() - locked)));
    }

    #[test]
    fn the_cage_is_gone_when_something_interrupts_her() {
        let mut goose = given("goose", MenuAct::Cage);
        pass(&mut goose, 1000.);
        interrupt(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn sir_booh_leaves_the_crumbs_alone() {
        let mut goose = alone("booh");
        crumbs(&goose.play);
        assert!(!busy(&goose));
        pass(&mut goose, 19_000.);
        assert_eq!(count(&goose, Kind::Prop), 7);
        pass(&mut goose, 3000.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn a_dot_on_her_own_body_does_not_make_her_flip() {
        for (helper, caught) in [("goose", Act::Snap), ("booh", Act::Giggle), ("raccoon", Act::Snap)] {
            for x in [20., 40., 60., 80.] {
                let mut goose = alone(helper);
                goose.play.with(|w| w.g.at = Point::new(900., 500.));
                goose.input(Input::Pointer(Point::new(900. + x, 560.), Look::Arrow));
                goose.input(Input::Menu(MenuAct::Laser));
                let (mut turns, mut caught_it) = (0, false);
                let mut dir = goose.play.with(|w| w.g.dir);
                for _ in 0..200 {
                    goose.step(16.);
                    let now = goose.play.with(|w| w.g.dir);
                    turns += usize::from(now != dir);
                    dir = now;
                    caught_it |= act(&goose) == caught;
                }
                assert!(turns <= 3 && caught_it, "{helper} at {x}: {turns}");
            }
        }
    }

    #[test]
    fn she_does_not_stop_in_mid_step_when_the_laser_goes_out() {
        let mut goose = given("goose", MenuAct::Laser);
        let mut left = false;
        while busy(&goose) {
            left = !left;
            goose.input(Input::Pointer(Point::new(if left { 100. } else { 1800. }, 500.), Look::Arrow));
            pass(&mut goose, 160.);
        }
        assert_ne!(act(&goose), Act::Walk);
    }

    #[test]
    fn a_cage_brings_her_back_onto_the_screen() {
        let mut goose = alone("goose");
        goose.play.with(|w| w.g.at.x = -158.);
        goose.input(Input::Menu(MenuAct::Cage));
        goose.step(16.);
        let bars = goose.play.with(|w| w.stage.iter().find(|n| n.tap.is_some()).unwrap().bounds());
        assert!(bars.x1 > 100., "{bars}");
    }
}
