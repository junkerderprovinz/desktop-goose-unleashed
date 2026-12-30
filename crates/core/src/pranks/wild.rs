//! What only happens on steroids.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;

use kurbo::{Affine, BezPath, Cap, Circle, Ellipse, Join, Point, Rect, RoundedRect, Shape, Size, Stroke, Vec2};
use peniko::{Color, Gradient};
use unicode_segmentation::UnicodeSegmentation;

use super::loot::{hold_still, upright};
use super::{hats, nonsense};
use crate::art::{Bit, Drawing, WHITE, rgb, round};
use crate::canvas::{Align, Block, Canvas, Face, Font, Group, Ink, Picture, Tint};
use crate::figure::{Act, STRIDE, WHOLE, draw_sprite};
use crate::mind::held;
use crate::motion::{along, bezier, ease, ease_in, ease_in_out, ease_out, mix, part, to_and_fro, wave};
use crate::raccoon::{FEET, Pose, REACH_LOW, Stance, fist, open};
use crate::script::next_frame;
use crate::settings::Helper;
use crate::shell::{Cue, Effect};
use crate::stage::{Depth, Id, Kind, Node};
use crate::words::letters;
use crate::world::{Play, World};

const TILT_MS: f64 = 900.;

/// Something that takes hold of the whole stage.
pub(crate) enum Sway {
    /// Around one of the lower corners, in degrees.
    Tilt {
        corner: Point,
        from: f64,
        to: f64,
        since: f64,
    },
    Quake {
        since: f64,
    },
}

impl World {
    /// Where the stage is while it sways.
    pub(crate) fn swayed(&self) -> Affine {
        match self.sway {
            Some(Sway::Tilt { corner, from, to, since }) => {
                let k = bezier(0.3, 1.4, 0.5, 1., part(self.now - since, TILT_MS));
                Affine::rotate_about(mix(from, to, k).to_radians(), corner)
            }
            Some(Sway::Quake { since }) => {
                let k = to_and_fro(self.now - since, 90.);
                Affine::translate((mix(-4., 5., k), mix(2., -3., k)))
            }
            None => Affine::IDENTITY,
        }
    }

    fn floor(&self) -> f64 {
        self.size.height - 60.
    }

    // The band has to stop even while the sound is turned off, or it would be back with the sound.
    fn hush_the_band(&mut self) {
        self.effects.push(Effect::Sound(Cue::Silence { ease: 0.4 }));
    }
}

/// A node over the whole screen.
pub(super) fn sheet(w: &World, look: impl Fn(&Node, &World, &mut dyn Canvas) + 'static) -> Node {
    Node::new(Kind::Prop, w.size, look)
}

/// Lets time pass and calls `each` with how much of it has, on every frame.
pub(super) async fn over(play: &Play, ms: f64, each: impl Fn(&mut World, f64)) {
    let start = play.now();
    loop {
        let age = play.with(|w| {
            let age = w.now - start;
            each(w, age);
            age
        });
        if age >= ms {
            return;
        }
        next_frame().await;
    }
}

/// A soft shine around letters, in rings of a reach and an opacity.
fn shine(text: &Block, at: Point, color: Color, rings: &[(f64, f32)], c: &mut dyn Canvas) {
    for &(reach, alpha) in rings {
        c.text(text, at, &Ink { fill: Color::TRANSPARENT.into(), edge: Some((color.with_alpha(alpha), 2. * reach)) });
    }
}

/// The cracks around a hit. Safety glass breaks like a spider web: straight cracks run out, rings join them,
/// and the middle is crushed white.
struct Web {
    hit: Point,
    /// Every crack as points, each with how far along the crack it is.
    arms: Vec<Vec<(Point, f64)>>,
    /// Both ends of a piece of a ring, and how far out it is.
    rings: Vec<(Point, Point, f64)>,
}

fn at_distance(arm: &[(Point, f64)], r: f64) -> Option<Point> {
    let next = arm.iter().skip(1).position(|(_, far)| *far >= r)? + 1;
    let ((p, near), (q, far)) = (arm[next - 1], arm[next]);
    Some(p.lerp(q, (r - near) / (far - near)))
}

impl Web {
    fn new(w: &mut World, hit: Point) -> Self {
        let far = w.size.max_side() * 0.6;
        let count = w.rng.usize(11..17);
        let mut arms: Vec<_> = (0..count).map(|i| crack_from(w, hit, i as f64 / count as f64 * TAU, far)).collect();
        let mut rings = vec![];
        let mut r = w.between(14., 22.);
        while r < far * 0.5 {
            for i in 0..count {
                if w.chance(0.3 + r / far) {
                    continue;
                }
                let a = at_distance(&arms[i], r * w.between(0.9, 1.1));
                let b = at_distance(&arms[(i + 1) % count], r * w.between(0.9, 1.1));
                rings.extend(a.zip(b).map(|(a, b)| (a, b, r)));
            }
            r *= w.between(1.5, 1.9);
        }
        // A long crack sometimes splits off a shorter one at a shallow angle.
        for i in 0..count {
            let arm = &arms[i];
            if arm.len() < 4 || w.chance(0.45) {
                continue;
            }
            let (from, run) = arm[w.rng.usize(2..arm.len() - 1)];
            let side = if w.rng.bool() { 1. } else { -1. };
            let turn = (arm[arm.len() - 1].0 - hit).atan2() + side * w.between(0.25, 0.6);
            let length = w.between(60., 220.);
            arms.push(vec![(from, run), (from + Vec2::from_angle(turn) * length, run + length)]);
        }
        Self { hit, arms, rings }
    }

    /// The stretch of the web between two distances from the hit, so every peck carries it further.
    fn stretch(&self, w: &mut World, from: f64, to: f64) -> BezPath {
        let mut path = BezPath::new();
        for arm in &self.arms {
            let mut begun = false;
            for pair in arm.windows(2) {
                let ((p, near), (q, far)) = (pair[0], pair[1]);
                if far <= from || near >= to {
                    continue;
                }
                let cut = |r: f64| p.lerp(q, (r - near) / (far - near));
                if !begun {
                    path.move_to(if near < from { cut(from) } else { p });
                    begun = true;
                }
                path.line_to(if far > to { cut(to) } else { q });
            }
        }
        for &(a, b, r) in &self.rings {
            if r > from && r <= to {
                // Rings bow outwards a little, the way the glass gives around the hit.
                let bow = 1. + w.between(0.04, 0.14);
                path.move_to(a);
                path.quad_to(self.hit + (a.midpoint(b) - self.hit) * bow, b);
            }
        }
        // Right around the hit the glass is crazed into many tiny splinters.
        if from == 0. {
            for _ in 0..26 {
                let angle = w.between(0., TAU);
                let start = self.hit + Vec2::from_angle(angle) * w.between(3., to.min(34.));
                let turn = angle + w.between(-1.4, 1.4);
                path.move_to(start);
                path.line_to(start + Vec2::from_angle(turn) * w.between(4., 12.));
            }
        }
        path
    }
}

fn crack_from(w: &mut World, hit: Point, angle: f64, far: f64) -> Vec<(Point, f64)> {
    let mut angle = angle + w.between(-0.18, 0.18);
    let length = far * w.between(0.45, 1.);
    let mut points = vec![(hit, 0.)];
    let (mut at, mut run) = (hit, 0.);
    while run < length {
        let step = w.between(18., 70.);
        let bend = if w.chance(0.25) { 0.22 } else { 0.05 };
        run += step;
        angle += w.between(-bend, bend);
        at += Vec2::from_angle(angle) * step;
        points.push((at, run));
    }
    points
}

/// The screen as she leaves it.
#[derive(Default)]
struct Glass {
    /// Where it is crushed, and since when.
    crush: Option<(BezPath, f64)>,
    cracks: Vec<(BezPath, f64)>,
}

impl Glass {
    fn draw(&self, now: f64, c: &mut dyn Canvas) {
        if let Some((path, since)) = &self.crush {
            let k = ease_out(part(now - since, 150.));
            c.begin(Group::Move(Affine::scale_about(mix(0.3, 1., k), path.bounding_box().center())));
            c.begin(Group::Fade(k));
            c.fill(path, &WHITE.with_alpha(0.55).into());
            c.stroke(path, &WHITE.with_alpha(0.8).into(), &sharp(0.8));
            c.end();
            c.end();
        }
        for (path, since) in &self.cracks {
            const LONGEST: f64 = 4000.;
            let k = ease_out(part(now - since, 300.));
            let line = |width: f64| if k < 1. { sharp(width).with_dashes(LONGEST * (1. - k), [LONGEST, LONGEST]) } else { sharp(width) };
            c.stroke(path, &Color::from_rgba8(210, 235, 255, 56).into(), &line(5.));
            c.begin(Group::Move(Affine::translate((0.8, 0.8))));
            c.stroke(path, &Color::from_rgba8(20, 30, 40, 102).into(), &line(1.2));
            c.end();
            c.stroke(path, &WHITE.with_alpha(0.95).into(), &line(0.9));
        }
    }
}

fn sharp(width: f64) -> Stroke {
    Stroke::new(width).with_caps(Cap::Butt).with_join(Join::Miter)
}

/// She turns to the glass and pecks at it, and every peck cracks it further until it gives.
pub(crate) fn crack(play: &Play) {
    play.perform(|play| async move {
        let spot = play.with(|w| Point::new(w.between(w.size.width * 0.25, w.size.width * 0.7), w.between(160., w.floor() - 220.)));
        play.walk_to(spot).await;
        let glass = Rc::new(RefCell::new(Glass::default()));
        let id = play.with(|w| {
            (w.g.dir, w.g.front) = (1., true);
            let glass = glass.clone();
            let node = sheet(w, move |_, w, c| glass.borrow().draw(w.now, c));
            w.stage.put(node, Depth::Top, w.now)
        });
        let _heal = play.at_the_end(move |play| {
            play.with(|w| {
                w.g.front = false;
                w.stage.fade(id, w.now + 5000., 1400.);
            });
        });
        play.wait(600.).await;
        let mut web = None;
        let mut was = 0.;
        for reach in [0., 40., 140., f64::INFINITY] {
            play.with(|w| {
                w.g.leaning_in = w.now + 150.;
                w.sound_at("tap", 1.2);
            });
            play.wait(80.).await;
            if reach > 0. {
                play.with(|w| {
                    let mut glass = glass.borrow_mut();
                    // The tip of her beak in the picture where it meets the glass.
                    let hit = w.g.at + Vec2::new(69., 150. - 150. * 1.3 * 0.39);
                    let web = web.get_or_insert_with(|| {
                        glass.crush = Some((crushed(w, hit), w.now));
                        Web::new(w, hit)
                    });
                    glass.cracks.push((web.stretch(w, was, reach), w.now));
                    w.sound_at("crack", if reach.is_infinite() { 1. } else { 0.45 });
                });
                was = reach;
            }
            play.wait(if reach == 140. { 900. } else { 620. }).await;
        }
        play.with(|w| {
            w.startle();
            w.g.front = false;
        });
        play.wait(700.).await;
        play.say("cracks", 2400.);
        play.wait(2400.).await;
    });
}

fn crushed(w: &mut World, hit: Point) -> BezPath {
    let mut path = BezPath::new();
    for i in 0..12 {
        let at = hit + Vec2::from_angle(f64::from(i) / 12. * TAU) * w.between(6., 13.);
        if i == 0 { path.move_to(at) } else { path.line_to(at) }
    }
    path.close_path();
    path
}

const RECRUITS: u32 = 6;
const RANK: f64 = 92.;
/// Marching speed in pixels per second, about one stride per beat.
const MARCH: f64 = 98.;

// They march in step with her, so every recruit shows the picture she shows.
fn troop(dir: f64) -> impl Fn(&Node, &World, &mut dyn Canvas) {
    move |_, w, c| {
        let col = w.g.col;
        let bob = if matches!(col % 4, 1 | 2) { -2. } else { 0. };
        let feet = Vec2::new(138. * 0.42, 0.);
        for i in 0..RECRUITS {
            let lane = if i % 2 == 0 { -8. } else { 26. };
            let at = w.g.at.to_vec2() + Vec2::new(-dir * f64::from(i + 1) * RANK, lane + bob);
            c.begin(Group::Move(Affine::translate(at + feet) * Affine::scale_non_uniform(dir, 1.) * Affine::translate(-feet)));
            draw_sprite(col, 3, 1., c);
            hats::on_double("goose-pickelhaube", col, 3, c);
            c.end();
        }
    }
}

/// A goose army marches across in spiked helmets, knives out, with her in front and the band playing.
pub(crate) fn army(play: &Play) {
    play.perform(|play| async move {
        let (dir, y) = play.with(|w| {
            let dir = if w.rng.bool() { 1. } else { -1. };
            (dir, w.g.at.y.max(120.).min(w.floor() - w.height() - 10.))
        });
        let out = |w: &World, far: f64| if dir > 0. { w.size.width + far } else { -w.width() - far };
        let start = play.with(|w| if dir > 0. { -w.width() - 20. } else { w.size.width + 20. });
        play.walk(start, y).await;
        let id = play.with(|w| {
            (w.g.dir, w.g.helmet) = (dir, true);
            w.errand.as_mut().unwrap().knife = true;
            w.cue(Cue::Band { tune: "march", from: 0. });
            let node = sheet(w, troop(dir));
            w.stage.put(node, Depth::Top, w.now)
        });
        let dismissed = play.at_the_end(move |play| {
            play.with(|w| {
                w.hush_the_band();
                w.g.helmet = false;
                w.stage.remove(id);
            });
        });
        play.with(|w| {
            let line = w.deal_text("marches");
            w.shout(line, 2600.);
            w.g.target = Some(Point::new(out(w, f64::from(RECRUITS) * RANK + 40.), y));
            w.g.arrived = false;
        });
        let mut first = None;
        while !play.with(|w| {
            let pace = in_step(w.g.walked, w.band.map(|band| band.beat), &mut first);
            w.errand.as_mut().unwrap().pace = Some(pace);
            w.g.arrived
        }) {
            next_frame().await;
        }
        drop(dismissed);
        play.errand(|e| (e.knife, e.pace) = (false, None));
        play.wait(300.).await;
        let back = play.with(|w| {
            w.g.at.x = out(w, 10.);
            w.way_back_in(-dir)
        });
        play.walk_to(back).await;
    });
}

/// How fast she has to walk to put a foot down on every beat. `first` keeps the stride she took on the first one.
fn in_step(walked: f64, beat: Option<f64>, first: &mut Option<f64>) -> f64 {
    let Some(beat) = beat else { return MARCH };
    let first = *first.get_or_insert_with(|| (walked / STRIDE - beat).round());
    (MARCH + ((first + beat) * STRIDE - walked) * 5.).max(20.)
}

/// She leans on the edge of the screen until everything on it tilts. A click puts it straight again.
pub(crate) fn tilt(play: &Play) {
    play.perform(|play| async move {
        let (side, spot) = play.with(|w| {
            let side = w.near_side();
            let x = if side < 0. { 4. } else { w.size.width - w.width() - 4. };
            (side, Point::new(x, w.floor() - w.height()))
        });
        play.walk_to(spot).await;
        play.with(|w| {
            w.g.dir = side;
            w.errand.as_mut().unwrap().shoving = true;
            w.act(Act::Walk, None);
        });
        let there = play.screenshot().await;
        let screen = play.with(|w| {
            w.captive = true;
            there.then(|| {
                let node = sheet(w, |node, w, c| {
                    // Seen at the corners once the picture is tilted.
                    c.begin(Group::Move(w.swayed().inverse()));
                    c.fill(&node.size.to_rect().to_path(0.1), &rgb(0x0b0d10).into());
                    c.end();
                    c.picture(&Picture::Screen, WHOLE, node.size.to_rect(), Tint::None);
                });
                w.stage.put(node, Depth::Ground, w.now)
            })
        });
        let _level = play.at_the_end(move |play| {
            play.with(|w| {
                (w.sway, w.captive) = (None, false);
                if let Some(id) = screen {
                    w.stage.remove(id);
                }
            });
        });
        play.wait(30.).await;
        let (corner, angle) = play.with(|w| {
            let corner = Point::new(if side < 0. { 0. } else { w.size.width }, w.size.height);
            let angle = -side * w.between(3., 6.);
            w.sway = Some(Sway::Tilt { corner, from: 0., to: angle, since: w.now });
            w.sound("tilt");
            (corner, angle)
        });
        play.wait(1400.).await;
        play.with(|w| {
            w.errand.as_mut().unwrap().shoving = false;
            w.act(Act::Idle, None);
        });
        play.say("tilts", 2400.);
        let since = play.now();
        while !play.with(|w| w.pressed >= since || w.now - since >= 12_000.) {
            next_frame().await;
        }
        play.with(|w| w.sway = Some(Sway::Tilt { corner, from: angle, to: 0., since: w.now }));
        play.say("straightened", 2200.);
        play.wait(TILT_MS).await;
    });
}

const SPRAY: Color = rgb(0xe8312a);
/// How far the letters of the spray font reach above the line they stand on, and how high they are with what hangs below.
const ABOVE: f64 = 0.937;
const TALL: f64 = 1.249;
/// How many puffs still show their soft edge.
const WET: usize = 24;

const CAN: Drawing = Drawing {
    view: Size::new(24., 44.),
    bits: &[
        Bit::Fill("M7 8H17A4 4 0 0 1 21 12V38A4 4 0 0 1 17 42H7A4 4 0 0 1 3 38V12A4 4 0 0 1 7 8Z", 0xd6332f, 1.),
        Bit::Fill("M3 8H21V15H3Z", 0xf1f1f1, 1.),
        Bit::Fill("M10 1H14A2 2 0 0 1 16 3V7A2 2 0 0 1 14 9H10A2 2 0 0 1 8 7V3A2 2 0 0 1 10 1Z", 0x2b2b2b, 1.),
    ],
};

/// What the spray can has done to the screen so far.
struct Wall {
    words: Block,
    at: Point,
    /// How wide the can sprays.
    nozzle: f64,
    /// Every letter begun so far with the puffs that landed on it.
    painted: Vec<(Rect, Vec<Circle>)>,
    /// Droplets beside the letters, from faint to strong.
    mist: [BezPath; 4],
    drips: Vec<Drip>,
    /// Where the paint lands right now.
    aim: Option<Point>,
}

struct Drip {
    top: Point,
    length: f64,
    born: f64,
}

/// Whether a text runs from right to left.
pub(super) fn leftward(text: &str) -> bool {
    text.contains(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}'))
}

/// The box of every letter in a line, in the order they are written.
fn frames(w: &World, line: &Block, at: Point) -> Vec<Rect> {
    let width = |text: &str| w.block(text, line.font, f64::from(u16::MAX), Align::Start).size.width;
    let mut frames = vec![];
    let (mut edge, mut after_space) = (0., false);
    for (i, letter) in line.text.grapheme_indices(true) {
        let end = width(&line.text[..i + letter.len()]);
        // Whether a space at the end counts is up to whoever measures.
        let start = if after_space { end - width(letter) } else { edge };
        (edge, after_space) = (end, letter.trim().is_empty());
        if !after_space {
            let x = if leftward(&line.text) { line.size.width - end } else { start };
            frames.push(Rect::from_origin_size(at + Vec2::new(x, 0.), (end - start, line.size.height)));
        }
    }
    frames
}

impl Wall {
    fn new(w: &mut World) -> Self {
        let tag = w.text("tag");
        // He paints with his arm, which does not reach as far as her neck.
        let most = if w.who == Some(Helper::Raccoon) { 130. } else { 170. };
        let size = (w.size.width * 0.8 / (tag.encode_utf16().count() as f64 * 0.55)).min(most);
        let stand = w.between(w.size.height * 0.3, w.size.height * 0.55);
        let words = w.block(tag, Font::new(Face::Spray, size, 400, TALL), f64::from(u16::MAX), Align::Start);
        let at = Point::new((w.size.width - words.size.width) / 2., stand - ABOVE * size);
        Self { words, at, nozzle: size * 0.11, painted: vec![], mist: Default::default(), drips: vec![], aim: None }
    }

    /// Where she stands to hold the can to this place.
    fn beside(&self, w: &World, x: f64) -> Point {
        let size = self.words.font.size;
        let ahead = w.ahead(Point::new(w.width() * 0.75 + size * 0.3, 0.), self.way());
        Point::new(x - ahead, self.at.y + (ABOVE - 0.5) * size)
    }

    /// Where he stands so that the paint lands at this place when he stretches his arm out.
    fn at_arms_length(&self, w: &World, x: f64) -> Point {
        let size = self.words.font.size;
        Point::new(x - w.ahead(SHOULDER + Vec2::new(JET, 0.), self.way()), self.at.y + (ABOVE - 0.36) * size + 12. - SHOULDER.y)
    }

    /// The side the letters run to.
    fn way(&self) -> f64 {
        if leftward(&self.words.text) { -1. } else { 1. }
    }

    /// Both sides of a letter, in the order the can gets to them.
    fn edges(&self, frame: &Rect) -> (f64, f64) {
        if self.way() > 0. { (frame.x0, frame.x1) } else { (frame.x1, frame.x0) }
    }

    /// The can covers a letter in strokes up and down, one beside the other. This sprays from one part of that way to another.
    fn spray(&mut self, w: &mut World, lanes: f64, from: f64, to: f64) {
        let (nozzle, from_the_right) = (self.nozzle, self.way() < 0.);
        let (frame, puffs) = self.painted.last_mut().expect("a letter to paint");
        let mut u = from;
        while u <= to {
            let lane = (u * lanes).floor().min(lanes - 1.);
            let along = (u * lanes).fract();
            let up = if lane % 2. == 1. { 1. - along } else { along };
            let across = (lane + 0.5) / lanes;
            let across = if from_the_right { 1. - across } else { across };
            let at = frame.origin() + Vec2::new(across * frame.width(), up * frame.height());
            let at = at + Vec2::new(w.between(-2., 2.), w.between(-2., 2.));
            // Nobody wastes paint below the letters.
            self.aim = Some(Point::new(at.x, at.y.min(self.at.y + (ABOVE + 0.06) * self.words.font.size)));
            puffs.push(Circle::new(at, nozzle * w.between(0.8, 1.2)));
            if w.chance(0.8) {
                let aside = Vec2::new(w.between(-1.6, 1.6), w.between(-1.6, 1.6)) * nozzle;
                let droplet = Circle::new(at + aside, w.between(0.6, 1.8));
                let strength = w.rng.usize(..self.mist.len());
                self.mist[strength].extend(droplet.path_elements(0.1));
            }
            u += 0.012;
        }
    }

    /// Too much paint in one spot runs down the wall.
    fn drip(&mut self, w: &mut World, frame: &Rect) {
        if w.chance(0.35) {
            let top = Point::new(frame.x0 + w.between(0.2, 0.8) * frame.width(), frame.y0 + frame.height() * 0.7);
            self.drips.push(Drip { top, length: w.between(18., 50.), born: w.now });
        }
    }

    fn draw(&self, now: f64, c: &mut dyn Canvas) {
        let whole = Rect::from_origin_size(self.at, self.words.size).inflate(60., 60.);
        c.begin(Group::Fade(1.));
        shine(&self.words, self.at, SPRAY, &[(18., 0.04), (11., 0.08), (7., 0.1), (4.5, 0.2)], c);
        c.text(&self.words, self.at, &Ink { fill: SPRAY.into(), edge: Some((rgb(0x2a0a08), 4.)) });
        // The letters only show where paint has landed, so everything without a puff on it is cut away.
        c.begin(Group::Erase);
        c.fill(&whole.to_path(0.1), &WHITE.into());
        c.begin(Group::Erase);
        self.cover(c);
        c.end();
        c.end();
        c.end();
        for (path, alpha) in self.mist.iter().zip([0.29, 0.38, 0.47, 0.56]) {
            c.fill(path, &SPRAY.with_alpha(alpha).into());
        }
        for Drip { top, length, born } in &self.drips {
            let run = length.min(60. * ease_in(part(now - born, 1600.)));
            if run > 0. {
                let mut path = BezPath::new();
                path.move_to(*top);
                path.line_to(*top + Vec2::new(0., run));
                c.stroke(&path, &SPRAY.into(), &round(3.));
            }
        }
    }

    // Two letters are covered puff by puff, and what was painted before them in one piece. Where puffs already
    // lie on each other nobody sees how soft they are, so only the last ones get a gradient of their own.
    fn cover(&self, c: &mut dyn Canvas) {
        let recent = self.painted.len().saturating_sub(2);
        if let (true, [(first, _), ..]) = (recent > 0, &self.painted[..]) {
            let done = Rect::from_center_size(self.painted[recent].0.center(), (0., first.height()));
            c.fill(&first.union(done).inflate(0., self.nozzle * 0.8).to_path(0.1), &WHITE.into());
        }
        let puffs: Vec<Circle> = self.painted[recent..].iter().flat_map(|(_, puffs)| puffs).copied().collect();
        let (dry, wet) = puffs.split_at(puffs.len().saturating_sub(WET));
        let dry: BezPath = dry.iter().flat_map(|puff| Circle::new(puff.center, puff.radius * 1.15).path_elements(0.1)).collect();
        c.fill(&dry, &WHITE.into());
        for puff in wet {
            let edge = puff.radius * 1.4;
            let soft = Gradient::new_radial(puff.center, edge as f32).with_stops([(0.5, WHITE), (1., WHITE.with_alpha(0.))]);
            c.fill(&Circle::new(puff.center, edge).to_path(0.1), &soft.into());
        }
    }
}

/// Spray paint, one big letter after the other, from a can she holds in her beak.
pub(crate) fn graffiti(play: &Play) {
    if play.with(|w| w.who == Some(Helper::Raccoon)) {
        return play.perform(by_hand);
    }
    play.perform(|play| async move {
        let (wall, frames, sprayed, can) = play.with(|w| {
            let wall = Wall::new(w);
            let frames = frames(w, &wall.words, wall.at);
            let wall = Rc::new(RefCell::new(wall));
            let look = wall.clone();
            let node = sheet(w, move |_, w, c| look.borrow().draw(w.now, c));
            let sprayed = w.stage.put(node, Depth::Top, w.now);
            let can = Node::new(Kind::Can, CAN.view, |node, _, c| CAN.paint(node.size.to_rect(), c));
            let can = w.stage.put(can, Depth::Before, w.now);
            w.take(can);
            (wall, frames, sprayed, can)
        });
        let _dry = play.at_the_end(move |play| {
            play.with(|w| {
                w.hum("spray", 0., 0.05);
                w.stage.fade(sprayed, w.now + 9000., 3000.);
            });
        });
        let down = play.at_the_end(move |play| {
            play.with(|w| {
                w.put_down(can);
                w.vanish_later(can, 20_000.);
            });
        });
        let first = play.with(|w| {
            let wall = wall.borrow();
            wall.beside(w, wall.edges(&frames[0]).0)
        });
        play.walk_to(first).await;
        for frame in frames {
            let lanes = play.with(|w| {
                let mut wall = wall.borrow_mut();
                wall.painted.push((frame, vec![]));
                // She walks along while she sprays, so the can stays at the letter.
                w.g.target = Some(wall.beside(w, wall.edges(&frame).1));
                w.g.arrived = false;
                w.hum("spray", 0.6, 0.03);
                (frame.width() / (wall.nozzle * 1.3)).ceil().max(2.)
            });
            let ms = 260. + lanes * 150.;
            let (start, mut last) = (play.now(), 0.);
            while last < 1. {
                let k = part(play.now() - start, ms);
                play.with(|w| wall.borrow_mut().spray(w, lanes, last, k));
                last = k;
                next_frame().await;
            }
            play.with(|w| {
                w.hum("spray", 0., 0.05);
                wall.borrow_mut().drip(w, &frame);
            });
            while !play.with(|w| w.g.arrived) {
                next_frame().await;
            }
            play.wait(120.).await;
        }
        drop(down);
        play.with(World::honk);
        play.say("tags", 2400.);
        play.wait(2400.).await;
    });
}

/// Where his arm begins, from the corner of his frame, how long it is, and how far from there the paint lands.
const SHOULDER: Point = Point::new(47., 76.);
const ARM: f64 = 42.;
const JET: f64 = 100.;
/// How long one stroke up or down takes him.
const STROKE_MS: f64 = 230.;
/// Where he holds the can, and where the paint comes out of it.
const IN_HIS_FIST: Vec2 = Vec2::new(7., 19.);
const NOZZLE: Point = Point::new(16.5, 5.);

/// He follows every stroke with his whole arm, shakes the can when it runs low, and steps back to admire the result.
async fn by_hand(play: Play) {
    let (wall, frames, sprayed, can) = play.with(|w| {
        let wall = Wall::new(w);
        let frames = frames(w, &wall.words, wall.at);
        let wall = Rc::new(RefCell::new(wall));
        let (look, spray) = (wall.clone(), wall.clone());
        let node = sheet(w, move |_, w, c| look.borrow().draw(w.now, c));
        let sprayed = w.stage.put(node, Depth::Behind, w.now);
        let can = Node::new(Kind::Prop, Size::ZERO, move |_, w, c| draw_can(w, spray.borrow().aim, spray.borrow().nozzle, c));
        (wall, frames, sprayed, w.stage.put(can, Depth::Before, w.now))
    });
    let way = wall.borrow().way();
    let _dry = play.at_the_end(move |play| {
        play.with(|w| {
            w.hum("spray", 0., 0.05);
            w.stage.remove(can);
            w.stage.fade(sprayed, w.now + 9000., 3000.);
        });
    });
    let first = play.with(|w| {
        let wall = wall.borrow();
        wall.at_arms_length(w, wall.edges(&frames[0]).0)
    });
    hold_still(&play, upright("grin", [fist(84., 66.), open(78., 87.)]));
    play.walk_to(first).await;
    play.with(|w| w.g.dir = way);
    rattle(&play).await;
    for (i, frame) in frames.iter().enumerate() {
        if i > 0 && i == frames.len() / 2 {
            rattle(&play).await;
        }
        let (from, to) = wall.borrow().edges(frame);
        let (lanes, ms) = play.with(|w| {
            let mut wall = wall.borrow_mut();
            wall.painted.push((*frame, vec![]));
            let lanes = (frame.width() / (wall.nozzle * 1.3)).ceil().max(2.);
            let ms = lanes * STROKE_MS;
            // He shuffles along with the paint.
            w.g.target = Some(wall.at_arms_length(w, to));
            w.g.arrived = false;
            w.errand.as_mut().unwrap().pace = Some((to - from).abs() / ms * 1000.);
            w.hum("spray", 0.6, 0.03);
            (lanes, ms)
        });
        let last = Cell::new(0.);
        over(&play, ms, |w, age| {
            let k = part(age, ms);
            let mut wall = wall.borrow_mut();
            wall.spray(w, lanes, last.replace(k), k);
            let pose = wall.aim.map(|aim| painting(w, aim));
            w.errand.as_mut().unwrap().posture = pose;
        })
        .await;
        play.with(|w| {
            let mut wall = wall.borrow_mut();
            wall.aim = None;
            w.hum("spray", 0., 0.05);
            wall.drip(w, frame);
        });
        while !play.with(|w| w.g.arrived) {
            next_frame().await;
        }
        play.wait(120.).await;
    }
    // The can goes to the floor.
    hold_still(&play, Pose::stooped("grin", [fist(REACH_LOW.x, REACH_LOW.y), open(80., 104.)]));
    play.wait(420.).await;
    let back = play.with(|w| {
        w.stage.remove(can);
        let at = w.spot(w.g.puppet.grip()) - IN_HIS_FIST;
        let empty = Node::new(Kind::Can, CAN.view, |node, _, c| CAN.paint(node.size.to_rect(), c)).placed(at.x, at.y);
        let empty = w.stage.put(empty, Depth::Behind, w.now);
        w.vanish_later(empty, 20_000.);
        let errand = w.errand.as_mut().unwrap();
        (errand.posture, errand.pace) = (None, None);
        let wall = wall.borrow();
        let low = wall.at.y + ABOVE * wall.words.font.size + 24.;
        Point::new(w.size.width / 2. - FEET.x, low.min(w.floor() - w.height()))
    });
    play.walk_to(back).await;
    over(&play, 1900., |w, age| {
        // First to one side, then to the other, the way one looks at art.
        let nod = along(&[(0., 0.), (0.25, -11.), (0.5, -11.), (0.75, 11.), (1., 11.)], part(age, 1900.), ease_in_out);
        w.errand.as_mut().unwrap().posture = Some(Pose { nod, tail: 10. * wave(age / 900.), ..Pose::new(Stance::Away, "calm") });
    })
    .await;
    hold_still(&play, Pose::new(Stance::Toward, "grin"));
    play.with(World::honk);
    play.say("tags", 2400.);
    play.wait(2400.).await;
}

/// The ball inside the can has to run, so he shakes it twice.
async fn rattle(play: &Play) {
    play.sound("rattle");
    over(play, 700., |w, age| {
        let shakes = age % 360. < 260.;
        let up = if shakes { 16. * wave(age % 360. / 130.) } else { 0. };
        let hands = [fist(82., 58. + up), open(78., 87.)];
        w.errand.as_mut().unwrap().posture = Some(Pose { nod: -0.3 * up, ..upright("grin", hands) });
    })
    .await;
}

/// His arm points at the place where the paint lands, and his eyes follow.
fn painting(w: &World, aim: Point) -> Pose {
    let to = aim - w.spot(SHOULDER);
    let to = Vec2::new(to.x * w.g.dir, to.y);
    // Any higher and the can would hide his snout.
    let palm = SHOULDER + Vec2::from_angle(to.atan2().max(-0.35)) * ARM;
    Pose { nod: 0.4 * to.atan2().to_degrees(), lean: -3., ..upright("grin", [fist(palm.x, palm.y), open(78., 87.)]) }
}

/// The can in his fist, tilted with his arm, and the paint on its way to the wall.
fn draw_can(w: &World, aim: Option<Point>, wide: f64, c: &mut dyn Canvas) {
    let grip = w.g.puppet.grip();
    let tilt = 0.5 * (grip - SHOULDER).atan2().clamp(-1., 1.);
    let place = Affine::translate(w.spot(grip).to_vec2())
        * Affine::scale_non_uniform(w.g.dir, 1.)
        * Affine::rotate(tilt)
        * Affine::translate(-IN_HIS_FIST);
    if let Some(aim) = aim {
        let from = place * NOZZLE;
        let to = aim - from;
        let across = Vec2::new(-to.y, to.x).normalize();
        let paint = |alpha: f32| SPRAY.with_alpha(alpha);
        for (share, alpha) in [(1., 0.16), (0.6, 0.24), (0.3, 0.3)] {
            let end = across * wide * share * (1. + 0.12 * wave(w.now / 47.));
            let mut jet = BezPath::new();
            jet.move_to(from - across * 1.2);
            jet.line_to(aim - end);
            jet.quad_to(aim + to.normalize() * wide * 0.7 * share, aim + end);
            jet.line_to(from + across * 1.2);
            jet.close_path();
            let thin = Gradient::new_linear(from, aim).with_stops([(0., paint(alpha * 2.)), (1., paint(alpha))]);
            c.fill(&jet, &thin.into());
        }
    }
    c.begin(Group::Move(place));
    CAN.paint(CAN.view.to_rect(), c);
    c.end();
    w.draw_near_arm(c);
}

impl World {
    /// Takes a thing away after a while, from one moment to the next.
    fn vanish_later(&mut self, id: Id, ms: f64) {
        let at = self.now + ms;
        if let Some(node) = self.stage.get_mut(id) {
            node.ends = Some(at);
        }
    }
}

const BELLOW_MS: f64 = 2000.;
/// How long her head takes to come forward.
const SNAP_OUT_MS: f64 = 170.;
/// The tip of her open beak in the stretched-out honk, as large as the fury makes her.
const BEAK_OUT: Vec2 = Vec2::new(140., 28.);
const BLAST_MS: f64 = 800.;
const FURY: Vec2 = Vec2::new(1.12, 1.12);
const FULL_OF_AIR: Vec2 = Vec2::new(1.32, 1.26);
const AS_USUAL: Vec2 = Vec2::new(1., 1.);

/// The beam from the tip of her beak to the edge of the screen, drawn to the right from there and flipped if she looks left.
fn beam(w: &World, tip: Point) -> Node {
    let dir = w.g.dir;
    let length = if dir > 0. { w.size.width - tip.x } else { tip.x } + 40.;
    let red = |alpha: f32| Color::from_rgb8(255, 40, 30).with_alpha(alpha);
    let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        let age = node.age(w.now);
        let open = ease_out(part(age, 140.));
        let shut = node.fades.map_or(0., |(from, ms)| ease_in(part(w.now - from, ms)));
        c.begin(Group::Move(Affine::scale_non_uniform(dir * open.max(0.001), (mix(0.3, 1., open) * (1. - shut)).max(0.001))));
        for (more, alpha) in [(14., 0.06), (9., 0.12), (5., 0.25), (2., 0.35), (0., 1.)] {
            let lens = Ellipse::new((length / 2., 0.), (length / 2. + more, 32. + more), 0.);
            c.fill(&lens.to_path(0.1), &rgb(0xff2a2a).with_alpha(alpha).into());
        }
        let hum = |ms: f64, c: &mut dyn Canvas, draw: &dyn Fn(&mut dyn Canvas)| {
            let k = to_and_fro(age, ms);
            c.begin(Group::Move(Affine::scale_non_uniform(1., mix(1., 0.8, k))));
            c.begin(Group::Fade(mix(1., 0.9, k)));
            draw(c);
            c.end();
            c.end();
        };
        hum(50., c, &|c| {
            let glow = Color::from_rgb8(255, 70, 40);
            let stops = [(0.3, WHITE), (0.6, glow.with_alpha(0.6)), (0.72, glow.with_alpha(0.))];
            let muzzle = Gradient::new_radial((0., 0.), 18. * std::f32::consts::SQRT_2).with_stops(stops);
            c.fill(&Circle::new((0., 0.), 18.).to_path(0.1), &muzzle.into());
        });
        hum(70., c, &|c| {
            let ray = Rect::new(0., -32., length, 32.);
            c.shadow(ray.inflate(10., 10.), 42., 26., Color::from_rgb8(255, 50, 30).with_alpha(0.4));
            let hot = rgb(0xffd9cf);
            let stops = [(0.08, red(0.)), (0.26, red(0.55)), (0.44, hot), (0.5, WHITE), (0.56, hot), (0.74, red(0.55)), (0.92, red(0.))];
            let heat = Gradient::new_linear((0., ray.y0), (0., ray.y1)).with_stops(stops);
            c.fill(&RoundedRect::from_rect(ray, 32.).to_path(0.1), &heat.into());
        });
        c.end();
    };
    Node::new(Kind::Prop, Size::new(length, 64.), look).placed(tip.x - 5., tip.y - 5.)
}

fn blast(tip: Point) -> Node {
    let look = |node: &Node, w: &World, c: &mut dyn Canvas| {
        let k = ease_out(part(node.age(w.now), BLAST_MS));
        let border = mix(5., 1., k);
        c.begin(Group::Move(Affine::translate((border, border)) * Affine::scale(mix(1., 22., k))));
        c.stroke(
            &Circle::new((0., 0.), 20. + border / 2.).to_path(0.01),
            &WHITE.with_alpha(0.85 * (1. - k as f32)).into(),
            &Stroke::new(border),
        );
        c.end();
    };
    Node::new(Kind::Prop, Size::new(40., 40.), look).placed(tip.x, tip.y)
}

fn lost_feather() -> Node {
    let mut node = Node::new(Kind::Prop, Size::new(44., 44. * 260. / 228.), |node, w, c| {
        let k = part(node.age(w.now), 1300.);
        let path = |from: f64, half: f64, to: f64| along(&[(0., from), (0.5, half), (1., to)], k, ease_in_out);
        let middle = (node.size.to_vec2() / 2.).to_point();
        // It is laid down at an angle, so the way it drifts has to be turned back first.
        let drift = Affine::rotate(-node.turn.to_radians()) * Vec2::new(path(-12., 10., 0.), path(-80., -40., 0.)).to_point();
        let turn = path(-15. - node.turn, 60. - node.turn, 0.);
        c.begin(Group::Move(Affine::translate(drift.to_vec2()) * Affine::rotate_about(turn.to_radians(), middle)));
        c.begin(Group::Fade(path(0., 1., 1.)));
        c.picture(&Picture::of("props/feather"), WHOLE, node.size.to_rect(), Tint::None);
        c.end();
        c.end();
    })
    .litter();
    node.turn = 35.;
    node
}

/// Red in the face, one long breath in, then a honk that shakes the screen. Afterwards a few feathers and a straight face.
pub(crate) fn tantrum(play: &Play) {
    play.perform(|play| async move {
        let _composed = play.at_the_end(|play| {
            play.with(|w| {
                (w.g.furious, w.g.swell, w.g.shivered) = (0., AS_USUAL, f64::MIN);
                w.sway = None;
            });
        });
        play.act(Act::Idle, None);
        play.with(|w| w.sound_at("hiss", 0.6));
        over(&play, 800., |w, age| {
            w.g.furious = ease(part(age, 500.));
            w.g.swell = AS_USUAL.lerp(FURY, w.g.furious);
        })
        .await;
        play.act(Act::Inhale, None);
        play.sound("inhale");
        over(&play, 1200., |w, age| w.g.swell = FURY.lerp(FULL_OF_AIR, ease_in_out(part(age, 1150.)))).await;
        play.act(Act::Bellow, None);
        play.cue(Cue::Bellow);
        let let_go = |w: &mut World, age: f64| w.g.swell = FULL_OF_AIR.lerp(FURY, bezier(0.3, 0., 0.3, 1.4, part(age, 220.)));
        over(&play, SNAP_OUT_MS, let_go).await;
        let ray = play.with(|w| {
            let tip = Point::new(w.across(BEAK_OUT.x), w.g.at.y + BEAK_OUT.y);
            let ray = w.stage.put(beam(w, tip), Depth::Top, w.now);
            let ring = w.stage.put(blast(tip), Depth::Top, w.now);
            w.vanish_later(ring, BLAST_MS);
            if !w.calm {
                w.sway = Some(Sway::Quake { since: w.now });
            }
            let text = w.text("bellow");
            w.whisper(text, BELLOW_MS);
            ray
        });
        let _off = play.at_the_end(move |play| play.remove(ray));
        over(&play, BELLOW_MS - SNAP_OUT_MS, |w, age| let_go(w, SNAP_OUT_MS + age)).await;
        play.with(|w| w.stage.fade(ray, w.now, 300.));
        play.wait(300.).await;
        play.with(|w| w.sway = None);
        play.act(Act::Unwind, None);
        let pale = |w: &mut World, age: f64| w.g.furious = 1. - ease(part(age, 600.));
        over(&play, 550., |w, age| {
            pale(w, age);
            w.g.swell = FURY.lerp(AS_USUAL, ease_in_out(part(age, 500.)));
        })
        .await;
        play.with(|w| {
            w.act(Act::Idle, None);
            w.g.shivered = w.now;
            for i in 0..4 {
                let i = f64::from(i);
                let at = w.g.at + Vec2::new(i * 45. - 20. + w.between(-8., 8.), w.between(105., 130.));
                let id = w.stage.put(lost_feather().placed(at.x, at.y), Depth::Behind, w.now);
                w.vanish_later(id, 15_000. + i * 2000.);
            }
        });
        over(&play, 900., |w, age| pale(w, 550. + age)).await;
        play.say("tantrums", 2400.);
        play.wait(2400.).await;
    });
}

const FLIGHT_MS: f64 = 3200.;
const NEXT_MS: f64 = 160.;

/// The way one thing takes through the air.
#[derive(Clone, Copy)]
struct Flight {
    id: Id,
    from: Point,
    /// How it lay before, in degrees.
    lay: f64,
    to: Vec2,
    turn: f64,
    moved: Vec2,
}

impl Flight {
    fn new(w: &mut World, id: Id) -> Self {
        let (from, size, lay) = w.stage.get(id).map_or((Point::ZERO, Size::ZERO, 0.), |n| (n.at, n.size, n.turn));
        let turn = w.between(-30., 30.);
        let to = from + Vec2::new(w.between(-260., 260.), w.between(-160., 120.));
        let to = w.within_reach(to, size) - from;
        Self { id, from, lay, to, turn, moved: Vec2::ZERO }
    }

    /// Takes the thing to a part of its way, unless somebody else has put it somewhere.
    fn reach(&mut self, w: &mut World, k: f64) {
        let k = ease_in_out(k);
        let Vec2 { x, y } = self.to;
        let path = |stops: [f64; 4]| along(&[(0., stops[0]), (0.3, stops[1]), (0.6, stops[2]), (1., stops[3])], k, |x| x);
        let moved = Vec2::new(path([0., x * 0.3, x * 0.7 + 60., x]), path([0., -90., y - 140., y]));
        let turn = path([0., self.turn, -self.turn, self.turn / 3.]);
        let last = self.from + self.moved;
        if let Some(node) = w.stage.get_mut(self.id).filter(|n| n.at == last) {
            (node.at, node.turn) = (self.from + moved, turn);
            self.moved = moved;
        }
    }
}

async fn take_off(play: Play, mut flights: Vec<Flight>) {
    let all = FLIGHT_MS + flights.len() as f64 * NEXT_MS;
    let start = play.now();
    while play.with(|w| {
        let age = w.now - start;
        for (i, flight) in flights.iter_mut().enumerate() {
            let age = age - i as f64 * NEXT_MS;
            if age >= 0. {
                flight.reach(w, part(age, FLIGHT_MS));
            }
        }
        age < all
    }) {
        next_frame().await;
    }
}

async fn drift_back(play: Play, mut flights: Vec<Flight>) {
    play.wait(20_000.).await;
    let start = play.now();
    flights.iter_mut().for_each(|f| f.moved = f.to);
    while play.now() - start < FLIGHT_MS {
        play.with(|w| flights.iter_mut().for_each(|f| f.reach(w, 1. - part(w.now - start, FLIGHT_MS))));
        next_frame().await;
    }
    play.with(|w| {
        for flight in &mut flights {
            flight.reach(w, 0.);
            if let Some(node) = w.stage.get_mut(flight.id).filter(|n| n.at == flight.from) {
                node.turn = flight.lay;
            }
        }
    });
}

impl World {
    /// Puts a few things down around him.
    fn litter(&mut self) {
        for _ in 0..3 {
            let photo = nonsense::snapshot(self);
            let to = self.random_spot();
            let y = to.y.min(self.size.height - photo.size.height - 60.);
            self.stage.put(photo.placed(to.x, y), Depth::Behind, self.now);
        }
    }
}

/// Things float up, circle once and come down somewhere else.
pub(crate) fn poltergeist(play: &Play) {
    play.perform(|play| async move {
        let flights: Vec<_> = play.with(|w| {
            w.act(Act::Giggle, Some(1600.));
            w.sound_at("moan", 0.6);
            w.effects.push(Effect::Haunt);
            if w.around().is_empty() {
                w.litter();
            }
            w.around().into_iter().take(8).map(|id| Flight::new(w, id)).collect()
        });
        let claim = |w: &mut World| {
            let line = w.deal_text("poltergeists");
            w.whisper(line, 2400.);
        };
        // What is in the air comes down, even if he is called away.
        play.aside(take_off(play.clone(), flights.clone()));
        play.wait(3400. + flights.len() as f64 * NEXT_MS).await;
        play.with(claim);
        play.sound("giggle");
        play.wait(2600.).await;
        play.aside(drift_back(play.clone(), flights));
    });
}

/// Every letter of a text on its own, in the middle of the screen, with its place in its word.
fn scattered(w: &World, text: &str) -> Vec<(Block, Point, usize)> {
    let font = Font::new(Face::Eerie, (w.size.width * 0.09).clamp(48., 130.), 400, 1.2);
    let set = |text: &str| w.block(text, font, f64::from(u16::MAX), Align::Start);
    let space = set("n n").size.width - 2. * set("n").size.width;
    let (mut x, mut placed) = (0., vec![]);
    for word in text.split(' ') {
        for (i, letter) in letters(word).into_iter().enumerate() {
            let block = set(letter);
            let width = block.size.width;
            placed.push((block, x, i));
            x += width;
        }
        x += space;
    }
    let long = x - space;
    let mirrored = leftward(text);
    let place = |(block, x, i): (Block, f64, usize)| {
        let x = if mirrored { long - x - block.size.width } else { x };
        let at = Point::new((w.size.width - long) / 2. + x, (w.size.height - block.size.height) / 2.);
        (block, at, i)
    };
    placed.into_iter().map(place).collect()
}

fn shaky(w: &World) -> Node {
    let letters = scattered(w, &w.text("behindYou"));
    sheet(w, move |node, w, c| {
        for (letter, at, i) in &letters {
            let age = node.age(w.now) + *i as f64 * 87.;
            let (x, y, turn) = [(0., 0., -2.), (0.5, -1., 0.), (1., -2., 2.), (0.5, -1., 1.)][(age / 45.) as usize % 4];
            let middle = *at + letter.size.to_vec2() / 2.;
            c.begin(Group::Move(Affine::translate((x, y)) * Affine::rotate_about(f64::to_radians(turn), middle)));
            c.text(letter, *at + Vec2::new(2., 3.), &Ink::plain(Color::BLACK.with_alpha(0.35)));
            shine(letter, *at, Color::from_rgb8(160, 255, 220), &[(12., 0.05), (8., 0.09), (5., 0.13), (2.5, 0.16)], c);
            c.text(letter, *at, &Ink::plain(rgb(0xe9f1ee)));
            c.end();
        }
    })
}

/// A warning in shaky letters. He knows nothing about it.
pub(crate) fn behind(play: &Play) {
    play.perform(|play| async move {
        let id = play.with(|w| {
            w.sound_at("moan", 0.5);
            w.stage.put(shaky(w), Depth::Top, w.now)
        });
        let _gone = play.at_the_end(move |play| play.with(|w| w.stage.fade(id, w.now, 1600.)));
        play.wait(2600.).await;
        play.with(|w| {
            w.g.dir = if w.g.at.x < w.size.width / 2. { 1. } else { -1. };
            w.act(Act::Giggle, Some(2400.));
            w.sound("giggle");
            let line = w.deal_text("giggles");
            w.whisper(line, 2400.);
        });
        play.wait(2400.).await;
    });
}

const BAR: f64 = 32.8;
const PAGE: Size = Size::new(400., 174.);
const TYPED: Font = Font::new(Face::Mono, 14., 400, 1.4);

fn notepad(title: Block, page: Rc<RefCell<Block>>) -> Node {
    let size = Size::new(PAGE.width, BAR + PAGE.height);
    Node::new(Kind::Prop, size, move |node, _, c| {
        let whole = node.size.to_rect();
        c.shadow(whole + Vec2::new(0., 16.), 10., 40., Color::BLACK.with_alpha(0.25));
        c.begin(Group::Clip(RoundedRect::from_rect(whole, 10.).to_path(0.1)));
        c.fill(&whole.to_path(0.1), &rgb(0xfffdf8).into());
        c.fill(&Rect::new(0., 0., whole.x1, BAR).to_path(0.1), &rgb(0xece6d9).into());
        for x in [17., 33., 49.] {
            c.fill(&Circle::new((x, BAR / 2.), 5.).to_path(0.1), &rgb(0xc9c0ad).into());
        }
        c.text(&title, Point::new(60., 8.), &Ink::plain(rgb(0x2b2a27)));
        let (page, at) = (page.borrow(), Point::new(16., BAR + 14.));
        shine(&page, at, Color::from_rgb8(120, 220, 180), &[(6., 0.06), (4., 0.1), (2., 0.18)], c);
        c.text(&page, at, &Ink::plain(rgb(0x3f6f5d)));
        c.end();
    })
}

/// A text window that types by itself. He brings his own.
pub(crate) fn editor(play: &Play) {
    play.perform(|play| async move {
        let blank = play.with(|w| w.block("", TYPED, PAGE.width - 32., Align::Start));
        let page = Rc::new(RefCell::new(blank.clone()));
        let (id, spot) = play.with(|w| {
            let at = Point::new(w.between(80., w.size.width - 480.), w.between(80., w.size.height - 380.));
            let title = w.block("untitled.txt", Font::new(Face::Sans, 12., 400, 1.4), PAGE.width, Align::Start);
            let id = w.stage.put(notepad(title, page.clone()).placed(at.x, at.y), Depth::Top, w.now);
            (id, at + Vec2::new(PAGE.width + 20., BAR - 20.))
        });
        let _closed = play.at_the_end(move |play| {
            play.with(|w| {
                w.hum("typing", 0., 0.05);
                w.stage.remove(id);
            });
        });
        play.walk_to(spot).await;
        let text = play.with(|w| {
            w.g.dir = -1.;
            w.hum("typing", 0.6, 0.02);
            format!("{}\n", w.text("booLine")).repeat(4)
        });
        for (i, letter) in text.char_indices() {
            let ms = play.with(|w| {
                let so_far = text[..i + letter.len_utf8()].trim_end_matches('\n');
                *page.borrow_mut() = w.block(so_far, TYPED, PAGE.width - 32., Align::Start);
                if letter == ' ' { 60. } else { w.between(60., 140.) }
            });
            play.wait(ms).await;
        }
        play.with(|w| {
            w.hum("typing", 0., 0.05);
            w.act(Act::Giggle, Some(1600.));
            w.sound("giggle");
        });
        play.wait(2600.).await;
        *page.borrow_mut() = blank;
        play.with(|w| {
            let line = w.deal_text("editors");
            w.whisper(line, 2400.);
        });
        play.wait(2400.).await;
    });
}

const POLE: Drawing = Drawing {
    view: Size::new(46., 72.),
    bits: &[
        Bit::Fill("M3 3.5A1.5 1.5 0 0 1 6 3.5V70.5A1.5 1.5 0 0 1 3 70.5Z", 0x7a5230, 1.),
        Bit::Fill("M1.5 3A3 3 0 0 0 7.5 3A3 3 0 0 0 1.5 3Z", 0xd9b44a, 1.),
    ],
};
const FLAG: &str = "M6 6H44L34 17L44 28H6Z";
const CLOTH: Drawing = Drawing { view: Size::new(46., 72.), bits: &[Bit::Fill(FLAG, 0xc8322b, 1.), Bit::Line(FLAG, 0x8e1f1a, 1.2, 1.)] };

fn banner(node: &Node, w: &World, c: &mut dyn Canvas) {
    let age = node.age(w.now);
    let k = bezier(0.3, 1.6, 0.6, 1., part(age, 400.));
    let plant = Affine::translate((0., mix(-40., 0., k))) * Affine::rotate_about(mix(-25., 0., k).to_radians(), (4., 72.));
    c.begin(Group::Move(plant));
    c.begin(Group::Fade(k.clamp(0., 1.)));
    let whole = node.size.to_rect();
    POLE.paint(whole, c);
    let wind = ease_in_out(to_and_fro(age, 900.));
    let mast = Vec2::new(6., 17.);
    let wave = Affine::skew(0., mix(0., -6., wind).to_radians().tan()) * Affine::scale_non_uniform(mix(1., 0.92, wind), 1.);
    c.begin(Group::Move(Affine::translate(mast) * wave * Affine::translate(-mast)));
    CLOTH.paint(whole, c);
    c.end();
    c.end();
    c.end();
}

/// In armour he storms the window in front, rams it twice with his lance and plants his banner on top.
pub(crate) fn castle(play: &Play) {
    play.perform(|play| async move {
        play.with(|w| {
            w.g.armoured = true;
            w.sound("whoosh");
        });
        let _undressed = play.at_the_end(|play| play.with(|w| w.g.armoured = false));
        play.say("sieges", 2200.);
        play.wait(1800.).await;
        let found = play.front().await.map(|window| window.place);
        let (keep, dir, gate, y) = play.with(|w| {
            // Without a window to take he settles for the taskbar.
            let taskbar = || Rect::from_origin_size((w.size.width / 2. - 120., w.size.height - 48.), (240., 48.));
            let keep = found.filter(|r| r.width() > 160. && r.y0 > 60. && w.size.to_rect().contains(r.center())).unwrap_or_else(taskbar);
            let dir = if keep.center().x > w.middle() { 1. } else { -1. };
            let gate = if dir > 0. { keep.x0 - w.width() + 12. } else { keep.x1 - 12. };
            (keep, dir, gate, (keep.y0 + 8.).min(w.floor() - w.height()))
        });
        let back = |far: f64| play.with(|w| Point::new(held(gate - dir * far, 8., w.size.width - w.width() - 8.), y));
        play.walk_to(back(280.)).await;
        play.errand(|e| e.pace = Some(560.));
        for _ in 0..2 {
            play.walk(gate, y).await;
            play.sound("knife");
            play.say("rams", 900.);
            play.with(|w| w.shaken = Some(w.now));
            // He backs off with his lance still on the gate.
            play.errand(|e| e.steady = true);
            play.walk_to(back(140.)).await;
            play.errand(|e| e.steady = false);
        }
        play.errand(|e| e.pace = None);
        let top = Point::new(keep.center().x, keep.y0);
        let above = play.with(|w| top - Vec2::new(w.width() / 2. + 30., w.height() - 4.));
        play.walk_to(above).await;
        let id = play.put(Node::new(Kind::Prop, POLE.view, banner).placed(top.x, top.y - 70.), Depth::Top);
        let _stays = play.at_the_end(move |play| play.with(|w| w.vanish_later(id, 15_000.)));
        play.with(|w| w.sound_at("whoosh", 0.5));
        play.wait(500.).await;
        play.say("conquests", 2800.);
        play.wait(2800.).await;
    });
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{Paper, goose, until};
    use crate::shell::{Beat, Input, Look, WindowInFront};

    fn begin(helper: &str, prank: &str) -> Goose {
        let mut goose = goose(json!({ "helper": helper }));
        goose.input(Input::Poke(format!("prank:{prank}")));
        assert!(busy(&goose), "{prank} did not start");
        goose
    }

    fn busy(goose: &Goose) -> bool {
        goose.play.with(|w| w.errand.is_some())
    }

    fn draw(goose: &Goose) {
        let mut paper = Paper::default();
        goose.draw(&mut paper);
        assert_eq!(paper.open, 0);
    }

    fn to_the_end(goose: &mut Goose) {
        assert!(until(goose, |goose, _| {
            draw(goose);
            !busy(goose)
        }));
    }

    fn wait(goose: &mut Goose, ms: f64) {
        let end = goose.play.now() + ms;
        until(goose, |goose, _| goose.play.now() >= end);
    }

    fn count(goose: &Goose, kind: Kind) -> usize {
        goose.play.with(|w| w.stage.count(kind))
    }

    /// Nothing of a prank may stick to her or to the stage.
    fn assert_as_usual(goose: &Goose) {
        goose.play.with(|w| {
            let g = &w.g;
            assert!(!g.front && !g.helmet && !g.armoured);
            assert_eq!((g.furious, g.swell), (0., AS_USUAL));
            assert!(w.sway.is_none() && !w.captive);
            assert!(w.loops.values().all(|level| *level == 0.), "{:?}", w.loops);
        });
    }

    fn pick_her_up(goose: &mut Goose) {
        let at = goose.play.with(|w| {
            let at = w.g.at + Vec2::new(w.width() / 2., w.height() / 2.);
            w.swayed() * at
        });
        goose.input(Input::Press(at));
        goose.input(Input::Pointer(at + Vec2::new(0., -20.), Look::Arrow));
        assert!(!busy(goose));
        goose.input(Input::Release(at));
        goose.step(16.);
        draw(goose);
    }

    #[test]
    fn the_glass_cracks_with_every_peck_and_heals_afterwards() {
        let mut goose = begin("goose", "crack");
        let mut cracks = 0;
        assert!(until(&mut goose, |goose, effects| {
            draw(goose);
            cracks += effects.iter().filter(|e| matches!(e, Effect::Sound(Cue::Clip { name, .. }) if name == "crack")).count();
            !busy(goose)
        }));
        assert_eq!((cracks, count(&goose, Kind::Prop)), (3, 1));
        assert_as_usual(&goose);
        wait(&mut goose, 6500.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn a_web_of_cracks_goes_on_where_the_last_peck_left_it() {
        let goose = goose(json!({}));
        goose.play.with(|w| {
            let hit = Point::new(900., 500.);
            for _ in 0..50 {
                let web = Web::new(w, hit);
                let distance = |p: Point| p.distance(hit);
                let inner = web.stretch(w, 0., 40.).bounding_box();
                assert!(inner.is_finite() && inner.width() < 200. && inner.height() < 200.);
                let outer = web.stretch(w, 140., f64::INFINITY);
                let ends = outer.segments().map(|s| kurbo::ParamCurve::start(&s));
                assert!(ends.map(distance).all(|d| d.is_finite() && d > 60.));
                assert!(web.arms.iter().all(|arm| at_distance(arm, f64::INFINITY).is_none()));
            }
        });
    }

    #[test]
    fn the_army_marches_by_and_goes_when_she_is_picked_up() {
        let mut goose = begin("goose", "army");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.helmet && (200. ..1500.).contains(&w.g.at.x))));
        draw(&goose);
        assert_eq!(count(&goose, Kind::Prop), 1);
        pick_her_up(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_as_usual(&goose);

        goose.input(Input::Poke("prank:army".into()));
        let mut stopped = false;
        assert!(until(&mut goose, |goose, effects| {
            draw(goose);
            stopped |= effects.contains(&Effect::Sound(Cue::Silence { ease: 0.4 }));
            !busy(goose)
        }));
        assert!(stopped);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_as_usual(&goose);
    }

    #[test]
    fn she_puts_a_foot_down_on_every_beat() {
        assert_eq!(in_step(300., None, &mut None), MARCH);
        let (mut walked, mut first) = (317., None);
        for frame in 0..1200 {
            let beat = f64::from(frame) * 0.016 * 1.9;
            walked += in_step(walked, Some(beat), &mut first) * 0.016;
        }
        let off = walked / STRIDE - 1200. * 0.016 * 1.9;
        assert!((off - off.round()).abs() < 0.1, "{off}");
        assert_eq!(in_step(9000., Some(0.), &mut Some(0.)), 20.);
    }

    #[test]
    fn the_band_sets_her_pace() {
        let mut goose = begin("goose", "army");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.helmet)));
        goose.input(Input::Band(Some(Beat { beat: 3.4, second: 1.8 })));
        wait(&mut goose, 1500.);
        assert_eq!(goose.play.with(|w| w.errand.as_ref().unwrap().pace), Some(20.));
    }

    #[test]
    fn a_click_puts_the_tilted_screen_straight() {
        let mut goose = begin("goose", "tilt");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.sway.is_some())));
        wait(&mut goose, 2000.);
        let angle = |goose: &Goose| goose.sway().as_coeffs()[1].asin().to_degrees();
        assert!((3. ..=6.).contains(&angle(&goose).abs()), "{}", angle(&goose));
        assert_eq!(goose.reach(), [Rect::new(0., 0., 1920., 1080.)]);
        goose.input(Input::Press(Point::new(1000., 200.)));
        goose.input(Input::Release(Point::new(1000., 200.)));
        wait(&mut goose, 880.);
        assert!(angle(&goose).abs() < 0.5);
        to_the_end(&mut goose);
        assert_as_usual(&goose);
    }

    #[test]
    fn the_tilt_ends_by_itself_and_takes_the_picture_of_the_screen_along() {
        let mut goose = begin("goose", "tilt");
        while !goose.step(16.).contains(&Effect::AskScreenshot) {}
        goose.input(Input::Screenshot(true));
        goose.step(16.);
        assert_eq!(count(&goose, Kind::Prop), 1);
        to_the_end(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_as_usual(&goose);

        goose.input(Input::Poke("prank:tilt".into()));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.sway.is_some())));
        wait(&mut goose, 500.);
        pick_her_up(&mut goose);
        assert_as_usual(&goose);
    }

    #[test]
    fn the_graffiti_gets_every_letter_and_fades() {
        let mut goose = begin("goose", "graffiti");
        to_the_end(&mut goose);
        assert_eq!((count(&goose, Kind::Prop), count(&goose, Kind::Can)), (1, 1));
        assert_as_usual(&goose);
        wait(&mut goose, 12_100.);
        assert_eq!((count(&goose, Kind::Prop), count(&goose, Kind::Can)), (0, 1));
        wait(&mut goose, 8000.);
        assert_eq!(count(&goose, Kind::Can), 0);
    }

    #[test]
    fn a_letter_takes_few_strokes_however_long_she_sprays() {
        let mut goose = begin("goose", "graffiti");
        let mut most = 0;
        until(&mut goose, |goose, _| {
            let mut paper = Paper::default();
            goose.draw(&mut paper);
            most = most.max(paper.strokes);
            most > 80 || goose.play.with(|w| w.errand.is_none())
        });
        assert!((30..=80).contains(&most), "{most}");
    }

    #[test]
    fn an_interrupted_graffiti_leaves_no_spraying_behind() {
        let mut goose = begin("goose", "graffiti");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.loops.get("spray") == Some(&0.6))));
        wait(&mut goose, 300.);
        pick_her_up(&mut goose);
        assert_as_usual(&goose);
        wait(&mut goose, 20_100.);
        assert_eq!((count(&goose, Kind::Prop), count(&goose, Kind::Can)), (0, 0));
    }

    #[test]
    fn he_follows_the_paint_with_his_arm_and_puts_the_can_down() {
        let mut goose = begin("raccoon", "graffiti");
        let (mut low, mut high) = (f64::MIN, f64::MAX);
        until(&mut goose, |goose, _| {
            draw(goose);
            goose.play.with(|w| {
                if w.loops.get("spray") == Some(&0.6) {
                    let hand = w.g.puppet.grip();
                    (low, high) = (low.max(hand.y), high.min(hand.y));
                }
                w.errand.is_none()
            })
        });
        assert!(low - high > 24., "his hand stays between {high} and {low}");
        assert_eq!((count(&goose, Kind::Prop), count(&goose, Kind::Can)), (1, 1));
        assert_as_usual(&goose);
        wait(&mut goose, 20_100.);
        assert_eq!(count(&goose, Kind::Can), 0);
    }

    #[test]
    fn letters_are_painted_in_the_order_they_are_read() {
        let goose = goose(json!({}));
        goose.play.with(|w| {
            let boxes = |text: &str| {
                let line = w.block(text, Font::new(Face::Spray, 100., 400, TALL), 9999., Align::Start);
                frames(w, &line, Point::new(10., 20.))
            };
            let xs = |text: &str| boxes(text).iter().map(|r| (r.x0, r.x1)).collect::<Vec<_>>();
            assert_eq!(xs("AB C"), [(10., 60.), (60., 110.), (160., 210.)]);
            assert_eq!(xs("אב ג"), [(160., 210.), (110., 160.), (10., 60.)]);
            assert_eq!((boxes("A")[0].y0, boxes("A")[0].height().round()), (20., 125.));
        });
    }

    #[test]
    fn every_language_has_letters_to_paint() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/words");
        for file in std::fs::read_dir(folder).unwrap() {
            let words = std::fs::read_to_string(file.unwrap().path()).unwrap();
            let mut goose = goose(json!({}));
            goose.input(Input::Words(words));
            goose.play.with(|w| {
                let line = w.block(w.text("tag"), Font::new(Face::Spray, 100., 400, TALL), 9999., Align::Start);
                assert!(!frames(w, &line, Point::ZERO).is_empty());
                assert!(!scattered(w, &w.text("behindYou")).is_empty());
            });
        }
    }

    #[test]
    fn a_tantrum_ends_with_four_feathers() {
        let mut goose = begin("goose", "tantrum");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.sway.is_some())));
        assert_eq!(goose.play.with(|w| w.g.furious), 1.);
        to_the_end(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 4);
        assert_as_usual(&goose);
        wait(&mut goose, 21_000.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn an_interrupted_tantrum_takes_the_beam_away_and_pales_at_once() {
        let mut goose = begin("goose", "tantrum");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.sway.is_some())));
        wait(&mut goose, 900.);
        assert_eq!(count(&goose, Kind::Prop), 1);
        pick_her_up(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_as_usual(&goose);
    }

    #[test]
    fn nothing_quakes_where_less_motion_is_wanted() {
        let mut goose = begin("goose", "tantrum");
        goose.input(Input::Calm(true));
        assert!(until(&mut goose, |goose, _| {
            assert!(goose.play.with(|w| w.sway.is_none()));
            !busy(goose)
        }));
    }

    fn egg(goose: &Goose) -> Id {
        let node = Node::new(Kind::Egg, Size::new(27., 34.), |_, _, _| {}).placed(900., 500.).litter();
        goose.play.put(node, Depth::Behind)
    }

    fn place(goose: &Goose, id: Id) -> (Point, f64) {
        goose.play.node(id, |n| (n.at, n.turn)).unwrap()
    }

    #[test]
    fn a_poltergeist_moves_things_and_later_puts_them_back() {
        let mut goose = goose(json!({ "helper": "booh", "mode": "quiet", "pranks": { "shout": false } }));
        let id = egg(&goose);
        goose.play.node(id, |n| n.turn = 3.);
        goose.input(Input::Poke("prank:poltergeist".into()));
        to_the_end(&mut goose);
        assert!(place(&goose, id).0.distance(Point::new(900., 500.)) > 1.);
        wait(&mut goose, 23_500.);
        let (at, turn) = place(&goose, id);
        assert!(at.distance(Point::new(900., 500.)) < 1e-6 && turn == 3.);
    }

    #[test]
    fn what_is_in_the_air_lands_when_he_is_called_away() {
        let mut goose = goose(json!({ "helper": "booh" }));
        let id = egg(&goose);
        goose.input(Input::Poke("prank:poltergeist".into()));
        wait(&mut goose, 1000.);
        pick_her_up(&mut goose);
        wait(&mut goose, 3000.);
        let landed = place(&goose, id);
        wait(&mut goose, 1000.);
        assert_eq!(landed, place(&goose, id));
    }

    #[test]
    fn a_poltergeist_haunts_what_lies_around_him_as_well() {
        let mut goose = goose(json!({ "helper": "booh", "mode": "quiet", "pranks": { "shout": false } }));
        goose.input(Input::Poke("prank:poltergeist".into()));
        assert!(until(&mut goose, |_, effects| effects.contains(&Effect::Haunt)));
    }

    #[test]
    fn a_poltergeist_brings_something_to_throw_if_nothing_lies_around() {
        let mut goose = begin("booh", "poltergeist");
        let things = |goose: &Goose| goose.play.with(|w| w.around().iter().map(|id| w.stage.get(*id).unwrap().at).collect::<Vec<_>>());
        wait(&mut goose, 20.);
        let before = things(&goose);
        assert!((2..=3).contains(&before.len()));
        to_the_end(&mut goose);
        assert!(std::iter::zip(before, things(&goose)).all(|(old, new)| old.distance(new) > 1.));
    }

    #[test]
    fn the_warning_fades_however_it_ends() {
        let mut goose = begin("booh", "behind");
        to_the_end(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 1);
        wait(&mut goose, 1700.);
        assert_eq!(count(&goose, Kind::Prop), 0);

        goose.input(Input::Poke("prank:behind".into()));
        wait(&mut goose, 500.);
        pick_her_up(&mut goose);
        wait(&mut goose, 1700.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn his_window_types_and_closes() {
        let mut goose = begin("booh", "editor");
        goose.step(16.);
        assert_eq!(count(&goose, Kind::Prop), 1);
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.loops.get("typing") == Some(&0.6))));
        to_the_end(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_as_usual(&goose);

        goose.input(Input::Poke("prank:editor".into()));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.loops.get("typing") == Some(&0.6))));
        pick_her_up(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert_eq!(goose.play.with(|w| w.loops["typing"]), 0.);
    }

    #[test]
    fn he_plants_his_banner_on_the_window_in_front() {
        let mut goose = begin("booh", "castle");
        while !goose.step(16.).contains(&Effect::AskFront) {}
        goose.input(Input::Front(Some(WindowInFront { id: 1, place: Rect::new(700., 400., 1300., 800.) })));
        to_the_end(&mut goose);
        let at = goose.play.with(|w| w.stage.iter().find(|n| n.kind == Kind::Prop).map(|n| n.at));
        assert_eq!(at, Some(Point::new(1000., 330.)));
        assert_as_usual(&goose);
        wait(&mut goose, 15_100.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn a_window_on_another_screen_is_not_worth_a_siege() {
        let mut goose = begin("booh", "castle");
        while !goose.step(16.).contains(&Effect::AskFront) {}
        goose.input(Input::Front(Some(WindowInFront { id: 1, place: Rect::new(2100., 400., 2900., 800.) })));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.shaken.is_some())));
        assert!(goose.play.with(|w| (w.g.at.x - 960.).abs() < 220.));
    }

    #[test]
    fn a_siege_without_a_window_takes_the_taskbar_and_can_be_called_off() {
        let mut goose = begin("booh", "castle");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.shaken.is_some())));
        assert!(goose.play.with(|w| (w.g.at.x - 960.).abs() < 220.));
        draw(&goose);
        pick_her_up(&mut goose);
        assert_as_usual(&goose);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn the_army_is_gone_before_she_comes_back() {
        let mut goose = begin("goose", "army");
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.helmet)));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| !w.g.helmet)));
        assert!(busy(&goose));
        assert_eq!(count(&goose, Kind::Prop), 0);
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.act == Act::Walk)));
        goose.play.with(|w| {
            let errand = w.errand.as_ref().unwrap();
            assert!(!errand.knife && errand.pace.is_none());
        });
    }

    #[test]
    fn she_holds_the_can_to_the_letter_whichever_way_the_text_runs() {
        for words in [include_str!("../../../../src/words/en.json"), include_str!("../../../../src/words/he.json")] {
            let mut goose = goose(json!({}));
            goose.input(Input::Words(words.into()));
            goose.play.with(|w| {
                let mut wall = Wall::new(w);
                let way = wall.way();
                let frame = frames(w, &wall.words, wall.at)[0];
                wall.painted.push((frame, vec![]));
                w.g.at = wall.beside(w, if way > 0. { frame.x0 } else { frame.x1 });
                w.g.dir = way;
                wall.spray(w, 6., 0., 0.1);
                let ahead = (wall.aim.unwrap().x - w.beak().x) * way;
                assert!((0. ..frame.width()).contains(&ahead), "{way}: {ahead}");
            });
        }
    }

    fn quiet_ghost() -> Goose {
        goose(json!({ "helper": "booh", "mode": "quiet", "pranks": { "shout": false } }))
    }

    #[test]
    fn what_a_poltergeist_throws_lands_on_the_screen() {
        for seed in 0..20 {
            let mut goose = quiet_ghost();
            let id = egg(&goose);
            goose.play.node(id, |n| n.at = Point::new(1890., 980.));
            goose.play.with(|w| w.rng.seed(seed));
            goose.input(Input::Poke("prank:poltergeist".into()));
            wait(&mut goose, 1000.);
            goose.play.drop_everything();
            wait(&mut goose, 5000.);
            let place = goose.play.node(id, |n| n.bounds()).unwrap();
            assert_eq!(place.intersect(Rect::new(0., 0., 1920., 1080.)), place, "{seed}");
        }
    }

    #[test]
    fn a_thing_somebody_put_back_himself_stays_there() {
        let mut goose = quiet_ghost();
        let id = egg(&goose);
        goose.input(Input::Poke("prank:poltergeist".into()));
        to_the_end(&mut goose);
        goose.play.node(id, |n| n.at = Point::new(900., 500.));
        wait(&mut goose, 25_000.);
        assert_eq!(place(&goose, id).0, Point::new(900., 500.));
    }

    #[test]
    fn a_thing_taken_out_of_the_air_stays_where_it_is_put() {
        let mut goose = quiet_ghost();
        let id = egg(&goose);
        goose.input(Input::Poke("prank:poltergeist".into()));
        wait(&mut goose, 1500.);
        goose.play.node(id, |n| n.at = Point::new(1880., 500.));
        wait(&mut goose, 30_000.);
        assert_eq!(place(&goose, id).0, Point::new(1880., 500.));
    }
}
