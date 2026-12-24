//! While the light is off the band plays and Sir Booh dances. The moment it goes on, he has done nothing at all.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::rc::Rc;

use kurbo::{Affine, BezPath, Circle, Ellipse, Line, Point, Rect, RoundedRect, Shape, Size, Stroke, Vec2};
use peniko::{Color, Gradient};

use crate::art::{path, rgb};
use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::figure::{Act, Pose, WHOLE, draw_ghost, frame_of, turned};
use crate::motion::{bezier, mix, part};
use crate::script::next_frame;
use crate::settings::Helper;
use crate::shell::{Cue, Effect};
use crate::stage::{Depth, Id, Kind, Node};
use crate::world::{Play, World};

/// How long he holds out if nobody turns on the light, and how long he plays innocent once somebody did.
const STAMINA_MS: f64 = 45_000.;
const INNOCENCE_MS: f64 = 500.;
/// The pace of the dance while no band sets it.
const BEATS_PER_SECOND: f64 = 2.04;
/// Beats in a phrase. Every move takes one.
const PHRASE: f64 = 8.;
const SIZE: f64 = 1.35;

const SWITCH: Size = Size::new(64., 92.);
const SLIDE_MS: f64 = 450.;
const OUT_OF_SIGHT: f64 = 110.;

type Tone = [f64; 3];
const TONES: [Tone; 5] = [[255., 61., 127.], [38., 198., 255.], [255., 214., 10.], [126., 235., 72.], [178., 92., 255.]];

fn css([r, g, b]: Tone, alpha: f64) -> Color {
    Color::new([r / 255., g / 255., b / 255., alpha].map(|v| v as f32))
}

/// A beam in every tone, bright at the lamp and soft towards its edges.
const BEAMS: [&str; TONES.len()] = ["props/beam1", "props/beam2", "props/beam3", "props/beam4", "props/beam5"];

/// Every two beats the lights pass their colours on.
fn lit(i: usize, beat: f64) -> usize {
    ((beat / 2.) as usize + i) % TONES.len()
}

fn tone(i: usize, beat: f64) -> Tone {
    TONES[lit(i, beat)]
}

fn smooth(k: f64) -> f64 {
    k * k * (3. - 2. * k)
}

/// How somebody stands at one moment of the dance.
#[derive(Clone, Copy)]
struct Step {
    x: f64,
    y: f64,
    turn: f64,
    width: f64,
    height: f64,
    pose: &'static str,
    dir: f64,
    /// The others trail along behind him.
    line: bool,
    /// They lean the same way he does instead of mirroring him.
    together: bool,
}

/// Whoever lags behind makes the same move, only that many beats later.
fn dance(beat: f64, lag: f64, screen: f64) -> Step {
    let b = beat % PHRASE - lag;
    let part = b - b.floor();
    let hop = (part * PI).sin();
    let odd = |v: f64| v.floor().rem_euclid(2.) == 1.;
    let sign = |yes: bool| if yes { 1. } else { -1. };
    let landing = (-part * 7.).exp();
    let still = Step {
        x: 0.,
        y: 0.,
        turn: 0.,
        width: 1. + 0.12 * landing,
        height: 1. - 0.15 * landing,
        pose: "idle",
        dir: 1.,
        line: false,
        together: false,
    };
    match (beat / PHRASE) as usize % 6 {
        0 => {
            let right = odd(b);
            let pose = if right { "boo" } else { "wave" };
            Step { y: -34. * hop, turn: sign(right) * 9. * hop, pose, dir: sign(b < 4.), ..still }
        }
        // Slapping knees and shoes, twice as fast as the beat.
        1 => {
            let right = odd(b * 2.);
            let pose = if right { "knock1" } else { "knock2" };
            let quick = (b * TAU).sin().abs();
            Step { x: sign(right) * 6., y: -22. * quick, turn: sign(right) * 13., pose, dir: sign(right), ..still }
        }
        // Once around in a good beat, then a wave until the next pair of beats.
        2 => {
            let k = b.rem_euclid(2.) / 1.3;
            let (pose, dir) = if k < 1. { turned(1. / 8. + smooth(k)) } else { ("wave", 1.) };
            Step { x: 70. * (b / PHRASE * TAU).sin(), y: -16. * hop, pose, dir, ..still }
        }
        3 => {
            let lean = (b * FRAC_PI_2).sin();
            let pose = if odd(b / 2.) { "giggle" } else { "blink" };
            Step { x: 84. * lean, y: -10. * hop, turn: 17. * lean, pose, dir: sign(lean > 0.), together: true, ..still }
        }
        4 => {
            let (sin, cos) = (b / PHRASE * TAU).sin_cos();
            let dir = sign(cos > 0.);
            let pose = if odd(b * 2.) { "fly1" } else { "fly2" };
            Step { x: screen * 0.27 * sin, y: -46. * (b * FRAC_PI_2).sin().abs(), turn: 8. * dir, pose, dir, line: true, ..still }
        }
        _ => {
            let air = (b.rem_euclid(4.) / 3.).min(1.);
            let pose = if air < 1. { "giggle" } else { "boo" };
            Step { y: -170. * (air * PI).sin(), turn: 360. * smooth(air), pose, dir: sign(b < 4.), ..still }
        }
    }
}

/// A patch of light one of the mirrors throws on the wall.
struct Fleck {
    tilt: f64,
    at: f64,
    tone: usize,
    glow: usize,
}

/// Flecks shine this brightly. The few steps let everything of one colour be drawn in one go.
const GLOWS: [f64; 4] = [0.4, 0.55, 0.7, 0.85];

/// Seconds a note takes to float away.
const NOTE_LIFE: f64 = 2.6;

struct Note {
    at: Point,
    age: f64,
    phase: f64,
    size: f64,
    double: bool,
    tone: Tone,
}

impl Note {
    fn draw(&self, c: &mut dyn Canvas) {
        let ink = css(self.tone, (self.age * 6.).min(1.) * (1. - self.age / NOTE_LIFE).max(0.)).into();
        let turn = 0.25 * (self.age * 4. + self.phase).sin();
        c.begin(Group::Move(Affine::translate(self.at.to_vec2()) * Affine::rotate(turn) * Affine::scale(self.size)));
        let mut heads = BezPath::new();
        let stems: &[f64] = if self.double { &[0., 15.] } else { &[0.] };
        for &x in stems {
            heads.extend(Ellipse::new((x, 0.), (6., 4.4), -0.35).to_path(0.1));
            heads.extend(Rect::new(x + 3.6, -27., x + 5.8, -1.).to_path(0.1));
        }
        c.fill(&heads, &ink);
        let flag = if self.double { "M3.6-28h17.2v5H3.6Z" } else { "M3.8-28Q6-19 13-15Q14-11 11.5-7Q12-14 3.8-18Z" };
        c.fill(&path(flag), &ink);
        c.end();
    }
}

struct Confetto {
    at: Point,
    speed: Vec2,
    turn: f64,
    spin: f64,
    flip: f64,
    width: f64,
    tone: usize,
}

const ROWS: usize = 12;
const AROUND: usize = 32;

/// The dark room: a mirror ball, its flecks of light going round, coloured beams, notes and confetti.
struct Room {
    beat: f64,
    flecks: Vec<Fleck>,
    /// How bright each mirror of the ball is on its own.
    mirrors: Vec<f64>,
    notes: Vec<Note>,
    confetti: Vec<Confetto>,
}

impl Room {
    fn new(beat: f64, w: &mut World) -> Self {
        let mut flecks = vec![];
        for row in -5..=5_i32 {
            let tilt = f64::from(row) / 5. * 1.05;
            let count = (26. * tilt.cos()).round() as i32;
            for i in 0..count {
                flecks.push(Fleck {
                    tilt,
                    at: (f64::from(i) + f64::from(row & 1) / 2.) / f64::from(count) * TAU,
                    tone: (i * 7 + row * 3 + 100) as usize % TONES.len(),
                    glow: w.rng.usize(..GLOWS.len()),
                });
            }
        }
        let mirrors = (0..ROWS * AROUND).map(|_| w.rng.f64()).collect();
        Self { beat, flecks, mirrors, notes: vec![], confetti: vec![] }
    }

    /// Lets a note go on every beat and confetti on every phrase.
    fn go_on(&mut self, beat: f64, singer: Point, w: &mut World) {
        let was = std::mem::replace(&mut self.beat, beat);
        let n = beat.floor() as usize;
        if n != was.floor() as usize {
            self.notes.push(Note {
                at: singer + Vec2::new(if n % 2 == 1 { 50. } else { -50. }, -10.),
                age: 0.,
                phase: w.between(0., TAU),
                size: w.between(0.9, 1.4),
                double: n.is_multiple_of(3),
                tone: TONES[n % TONES.len()],
            });
            if n.is_multiple_of(PHRASE as usize) && !w.calm {
                self.burst(w);
            }
        }
        let (dt, height) = (w.dt, w.size.height);
        for note in &mut self.notes {
            note.age += dt;
            note.at += Vec2::new((note.age * 3. + note.phase).sin() * 40., -85.) * dt;
        }
        for p in &mut self.confetti {
            p.speed.y += height * 0.95 * dt;
            p.speed *= (-1.5 * dt).exp();
            p.at += p.speed * dt;
            p.turn += p.spin * dt;
            p.flip += 7. * dt;
        }
        self.notes.retain(|note| note.age <= NOTE_LIFE);
        self.confetti.retain(|p| p.at.y <= height + 20.);
    }

    fn burst(&mut self, w: &mut World) {
        let Size { width, height } = w.size;
        for (x, inward) in [(0., 1.), (width, -1.)] {
            for _ in 0..70 {
                let angle = inward * w.between(0.12, 0.75) - FRAC_PI_2;
                self.confetti.push(Confetto {
                    at: Point::new(x, height * 0.96),
                    speed: Vec2::from_angle(angle) * w.between(0.55, 1.15) * height * 1.35,
                    turn: w.between(0., TAU),
                    spin: w.between(-9., 9.),
                    flip: w.between(0., TAU),
                    width: w.between(6., 11.),
                    tone: w.rng.usize(..TONES.len()),
                });
            }
        }
    }

    fn draw(&self, age: f64, w: &World, c: &mut dyn Canvas) {
        let drop = 1. - (1. - part(age, 700.)).powi(3);
        let spin = if w.calm { 0. } else { self.beat * 0.19 };
        let ball = Point::new(w.size.width / 2., w.size.height * 0.17);
        let radius = (w.size.height * 0.08).min(64.);
        let hangs = Point::new(ball.x, mix(-2. * radius, ball.y, drop));
        c.begin(Group::Glow);
        c.fill(&w.size.to_rect().to_path(0.1), &css([5., 5., 14.], 0.96 * part(age, 120.)).into());
        self.beams(drop, w, c);
        self.halo(hangs, radius * 3.2, c);
        self.sparkle(ball, spin, drop, w.size, c);
        c.end();
        self.mirror_ball(hangs, radius, -spin, c);
        self.notes.iter().for_each(|note| note.draw(c));
        let mut paper = TONES.map(|_| BezPath::new());
        for p in &self.confetti {
            let place = Affine::translate(p.at.to_vec2()) * Affine::rotate(p.turn);
            let piece = Rect::from_center_size((0., 0.), (p.width, p.width * 0.66 * p.flip.cos().abs()));
            paper[p.tone].extend(place * piece.to_path(0.1));
        }
        paper.iter().zip(TONES).filter(|(p, _)| !p.is_empty()).for_each(|(p, tone)| c.fill(p, &css(tone, 0.95).into()));
    }

    fn beams(&self, drop: f64, w: &World, c: &mut dyn Canvas) {
        let Size { width, height } = w.size;
        let reach = width.hypot(height) * 1.1;
        let wide = width * 0.085;
        for (i, (x, aim)) in [(-20., 0.32), (width * 0.27, 0.44), (width * 0.73, 0.56), (width + 20., 0.68)].into_iter().enumerate() {
            let swing = if w.calm { 0. } else { 0.24 * (self.beat * 0.39 + i as f64 * 1.7).sin() };
            let to = width * (aim + swing);
            let tone = tone(i, self.beat);
            let angle = (height + 30.).atan2(to - x) - FRAC_PI_2;
            c.begin(Group::Move(Affine::translate((x, -30.)) * Affine::rotate(angle)));
            c.begin(Group::Fade(drop));
            c.picture(&Picture::of(BEAMS[lit(i, self.beat)]), WHOLE, Rect::new(-wide, 0., wide, reach), Tint::None);
            c.end();
            c.end();
            let pool = Circle::new((0., 0.), wide * 1.5);
            let light = Gradient::new_radial(pool.center, pool.radius as f32).with_stops([css(tone, 0.5 * drop), css(tone, 0.)]);
            c.begin(Group::Move(Affine::translate((to, height * 0.93)) * Affine::scale_non_uniform(1., 0.24)));
            c.fill(&pool.to_path(0.1), &light.into());
            c.end();
        }
    }

    // Each mirror throws its fleck on a wall behind the ball, so the flecks stretch and speed up towards the sides.
    fn sparkle(&self, ball: Point, spin: f64, drop: f64, screen: Size, c: &mut dyn Canvas) {
        let pulse = 0.65 + 0.35 * (-self.beat.fract() * 4.).exp();
        let mut spots: BTreeMap<(usize, usize), BezPath> = BTreeMap::new();
        for fleck in &self.flecks {
            let (sin, cos) = (fleck.at + spin).sin_cos();
            let depth = cos * fleck.tilt.cos();
            if depth < 0.2 {
                continue;
            }
            let way = Vec2::new(
                sin * fleck.tilt.cos() / depth * screen.width * 0.24,
                screen.height * 0.3 + fleck.tilt.sin() / depth * screen.height * 0.34,
            );
            if !screen.to_rect().inflate(40., 40.).contains(ball + way) {
                continue;
            }
            let size = 5.5 / depth.sqrt();
            let spot = Ellipse::new(ball + way, (size / depth, size), way.atan2() * 0.4);
            spots.entry((fleck.tone, fleck.glow)).or_default().extend(spot.to_path(0.1));
        }
        for ((tone, glow), spots) in spots {
            c.fill(&spots, &css(TONES[tone].map(|v| mix(v, 255., 0.55)), GLOWS[glow] * pulse * drop).into());
        }
    }

    fn halo(&self, at: Point, radius: f64, c: &mut dyn Canvas) {
        let tone = tone(1, self.beat);
        let light =
            Gradient::new_radial(at, radius as f32).with_stops([(0., css(tone, 0.35)), (0.25, css(tone, 0.35)), (1., css(tone, 0.))]);
        c.fill(&Circle::new(at, radius).to_path(0.1), &light.into());
    }

    fn mirror_ball(&self, at: Point, radius: f64, spin: f64, c: &mut dyn Canvas) {
        let rope = Line::new((at.x, 0.), (at.x, at.y - radius)).to_path(0.1);
        c.stroke(&rope, &css([200., 205., 220.], 0.55).into(), &Stroke::new(2.));
        c.fill(&Circle::new(at, radius).to_path(0.1), &rgb(0x1b1d28).into());
        let mut mirrors: BTreeMap<[u8; 3], BezPath> = BTreeMap::new();
        for (i, own) in self.mirrors.iter().enumerate() {
            let (row, column) = ((i / AROUND) as f64, (i % AROUND) as f64);
            let across = |edge: f64| (column + edge) / AROUND as f64 * TAU + spin;
            let down = |edge: f64| ((row + edge) / ROWS as f64 - 0.5) * PI;
            let (middle, level) = (across(0.5), down(0.5));
            if middle.cos() < 0.04 {
                continue;
            }
            // A mirror flashes when it catches one of the lamps, and glows in some colour otherwise.
            let flash = (middle * 3. + own * 9. + row).sin().max(0.).powi(14);
            let shade = 0.22 + 0.5 * ((middle + 0.6).cos() * (level + 0.7).cos()).max(0.) + 0.25 * own;
            let few = |v: f64| (v * 6.).round() / 6.;
            let light = tone((own * 5.) as usize, self.beat).map(|v| ((v * 0.45 + 140.) * few(shade) + 255. * few(flash)) as u8);
            let corner = |a: f64, t: f64| {
                let (a, t) = (across(a), down(t));
                at + Vec2::new(a.sin() * t.cos(), t.sin()) * radius
            };
            let mirror = mirrors.entry(light).or_default();
            mirror.move_to(corner(0.06, 0.06));
            mirror.line_to(corner(0.94, 0.06));
            mirror.line_to(corner(0.94, 0.94));
            mirror.line_to(corner(0.06, 0.94));
            mirror.close_path();
        }
        mirrors.iter().for_each(|([r, g, b], mirrors)| c.fill(mirrors, &Color::from_rgb8(*r, *g, *b).into()));
    }
}

fn draw_switch(dark: bool, c: &mut dyn Canvas) {
    let [plate, rim, well, upper, lower] =
        if dark { [0x7b7467, 0x676053, 0x6c6558, 0x807a6d, 0x726b5d] } else { [0xf5f1e6, 0xcfc8b8, 0xd9d2c2, 0xe4dece, 0xfffdf6] }.map(rgb);
    let glow = rgb(0xff8a1f);
    let whole = Rect::new(2., 2., 62., 90.);
    if dark {
        c.shadow(whole, 9., 28., glow.with_alpha(0.55));
    } else {
        c.shadow(whole + Vec2::new(0., 3.), 9., 10., Color::BLACK.with_alpha(0.3));
    }
    let outline = RoundedRect::from_rect(whole, 9.).to_path(0.1);
    c.fill(&outline, &plate.into());
    c.stroke(&outline, &rim.into(), &Stroke::new(1.5));
    c.fill(&RoundedRect::new(13., 15., 51., 77., 5.).to_path(0.1), &well.into());
    c.fill(&Rect::new(15., 17., 49., 46.).to_path(0.1), &upper.into());
    c.fill(&Rect::new(15., 46., 49., 75.).to_path(0.1), &lower.into());
    let neon = Rect::new(26., 24., 38., 29.);
    if dark {
        c.shadow(neon, 2.5, 18., glow);
        c.shadow(neon, 2.5, 8., glow);
    }
    c.fill(&RoundedRect::from_rect(neon, 2.5).to_path(0.1), &rgb(if dark { 0xffb347 } else { 0xb9a58c }).into());
}

struct Friend {
    id: Id,
    x: f64,
    pose: Rc<Cell<&'static str>>,
}

impl Friend {
    fn turns_up(x: f64, w: &mut World) -> Self {
        let pose = Rc::new(Cell::new("idle"));
        let shown = pose.clone();
        let look = move |_: &Node, w: &World, c: &mut dyn Canvas| draw_ghost(&Pose::still(shown.get()), w.now, false, c);
        let mut node = Node::new(Kind::Prop, frame_of(Helper::Booh), look);
        node.pivot.y = node.size.height * 0.88;
        Self { id: w.stage.put(node, Depth::Behind, w.now), x, pose }
    }
}

/// What there is only while the light is off.
struct Show {
    room: Rc<RefCell<Room>>,
    room_id: Id,
    spot: Point,
    sway: f64,
    friends: Vec<Friend>,
}

struct Party {
    lamp: Id,
    /// Where the switch is once it has slid in.
    place: f64,
    side: f64,
    dark: Rc<Cell<bool>>,
    show: Option<Show>,
    /// Seconds into the tune, where the band picks it up again.
    song: f64,
    beat: f64,
    danced: f64,
    over: bool,
}

impl Party {
    fn flip(&mut self, off: bool, w: &mut World) {
        if self.dark.replace(off) == off {
            return;
        }
        w.sound("tap");
        if !off {
            self.stop_dancing(w);
            // Nothing happened here, he has been hanging around like this all evening.
            w.g.dir = if w.middle() < w.size.width / 2. { 1. } else { -1. };
            return;
        }
        // The switch may be flipped while he is still on his way to it.
        w.g.target = None;
        w.g.arrived = true;
        w.act(Act::Dance, None);
        let room = Rc::new(RefCell::new(Room::new(self.beat, w)));
        let shown = room.clone();
        let look = move |node: &Node, w: &World, c: &mut dyn Canvas| shown.borrow().draw(node.age(w.now), w, c);
        let room_id = w.stage.put(Node::new(Kind::Prop, w.size, look), Depth::Behind, w.now);
        w.stage.shift(self.lamp, Depth::Behind);
        self.show = Some(Show { room, room_id, spot: w.g.at, sway: 0., friends: vec![] });
        w.cue(Cue::Band { tune: "polka", from: self.song });
    }

    fn stop_dancing(&mut self, w: &mut World) {
        let Some(show) = self.show.take() else { return };
        // The band has to stop even if somebody turned the sound off in the meantime.
        w.effects.push(Effect::Sound(Cue::Silence { ease: 0.01 }));
        w.stage.remove(show.room_id);
        show.friends.iter().for_each(|friend| w.stage.remove(friend.id));
        w.g.posing = None;
        w.g.pose = Pose::still("idle");
        w.g.tilt = 0.;
        w.g.swell = Vec2::new(1., 1.);
        w.act(Act::Idle, None);
    }

    fn go_on(&mut self, w: &mut World) {
        let now = w.now;
        if let Some(lamp) = w.stage.get_mut(self.lamp) {
            lamp.at.x = self.place + self.side * OUT_OF_SIGHT * (1. - slide(lamp.age(now)));
        }
        let Some(show) = &mut self.show else { return };
        let (dt, Size { width, height }) = (w.dt, w.size);
        self.danced += dt * 1000.;
        match w.band {
            Some(band) => (self.beat, self.song) = (band.beat, band.second),
            None => self.beat += dt * BEATS_PER_SECOND,
        }
        let step = dance(self.beat, 0., width);
        let middle = Point::new((width - w.width()) / 2., height * 0.6);
        show.spot = show.spot.lerp(middle, 1. - (-dt * 5.).exp());
        show.sway = mix(show.sway, step.x, 1. - (-dt * 16.).exp());
        w.g.at = show.spot + Vec2::new(show.sway, step.y);
        w.g.dir = step.dir;
        w.g.posing = Some((step.pose, 1.));
        w.g.tilt = step.turn;
        w.g.swell = Vec2::new(step.width, step.height) * SIZE;
        show.company(self.beat, step, w);
        let singer = Point::new(w.middle(), w.g.at.y);
        show.room.borrow_mut().go_on(self.beat, singer, w);
    }
}

impl Show {
    // Two friends turn up after the first phrase and two more later on.
    fn company(&mut self, beat: f64, lead: Step, w: &mut World) {
        let invited = if beat < PHRASE {
            0
        } else if beat < PHRASE * 4. {
            2
        } else {
            4
        };
        while self.friends.len() < invited {
            self.friends.push(Friend::turns_up(self.spot.x, w));
        }
        for (i, friend) in self.friends.iter_mut().enumerate() {
            let rank = (1 + i / 2) as f64;
            // Side by side they mostly mirror him, in a conga line they trail along behind.
            let side = if i % 2 == 1 { 1. } else { -1. };
            let mirror = if lead.line || lead.together { 1. } else { side };
            let (step, beside) = if lead.line {
                (dance(beat, 0.55 * (i + 1) as f64, w.size.width), Vec2::ZERO)
            } else {
                (lead, Vec2::new(side * rank * 165., -rank * 26.))
            };
            friend.x = mix(friend.x, self.spot.x + step.x + beside.x, 1. - (-w.dt * 14.).exp());
            friend.pose.set(step.pose);
            let since = if i < 2 { PHRASE } else { PHRASE * 4. };
            let Some(node) = w.stage.get_mut(friend.id) else { continue };
            node.at = Point::new(friend.x, self.spot.y + step.y + beside.y);
            node.turn = step.turn * mirror;
            node.scale = Vec2::new(step.dir * mirror * step.width, step.height) * SIZE * 0.86;
            node.alpha = part(beat - since, 2.) * if i < 2 { 0.85 } else { 0.65 };
        }
    }
}

fn slide(age: f64) -> f64 {
    bezier(0.2, 0.9, 0.3, 1., part(age, SLIDE_MS))
}

pub(crate) fn party(play: &Play) {
    play.perform(|play| async move {
        let party = Rc::new(RefCell::new(play.with(put_up)));
        let (lamp, side) = (party.borrow().lamp, party.borrow().side);
        let host = party.clone();
        play.node(lamp, |node| {
            node.tap = Some(Rc::new(move |play, _| {
                play.with(|w| {
                    let mut party = host.borrow_mut();
                    let off = !party.dark.get();
                    party.flip(off, w);
                });
            }));
        });
        play.aside(keep_going(play.clone(), party.clone()));
        let host = party.clone();
        let _home = play.at_the_end(move |play| {
            play.with(|w| {
                let mut party = host.borrow_mut();
                party.stop_dancing(w);
                party.over = true;
                w.g.posing = None;
                if let Some(node) = w.stage.get_mut(lamp) {
                    node.tap = None;
                }
            });
        });

        lights_out(&play, &party, side).await;
        // He cannot help himself and is back at the switch two or three times before he behaves.
        let mut relapses = play.with(|w| w.rng.i32(2..=3));
        let tired = loop {
            while party.borrow().show.is_some() && party.borrow().danced < STAMINA_MS {
                next_frame().await;
            }
            let tired = party.borrow().dark.get();
            if tired {
                play.with(|w| party.borrow_mut().flip(false, w));
            }
            play.wait(INNOCENCE_MS).await;
            let dark = party.borrow().dark.get();
            if tired || (relapses <= 0 && !dark) {
                break tired;
            }
            relapses -= 1;
            play.errand(|e| e.pace = Some(2200.));
            if !dark {
                lights_out(&play, &party, side).await;
            }
        };
        play.say(if tired { "partied" } else { "innocent" }, 2600.);
        play.wait(2600.).await;
    });
}

fn put_up(w: &mut World) -> Party {
    let side = w.near_side();
    let place = if side < 0. { 26. } else { w.size.width - 90. };
    let dark = Rc::new(Cell::new(false));
    let shown = dark.clone();
    let look = move |_: &Node, _: &World, c: &mut dyn Canvas| draw_switch(shown.get(), c);
    let lamp = Node::new(Kind::Prop, SWITCH, look).placed(place + side * OUT_OF_SIGHT, w.size.height * 0.4);
    let lamp = w.stage.put(lamp, Depth::Behind, w.now);
    Party { lamp, place, side, dark, show: None, song: 0., beat: 0., danced: 0., over: false }
}

async fn lights_out(play: &Play, party: &RefCell<Party>, side: f64) {
    let reach = play.with(|w| {
        let x = if side < 0. { 92. } else { w.size.width - 92. - w.width() };
        Point::new(x, w.size.height * 0.4 - 14.)
    });
    play.walk_to(reach).await;
    play.with(|w| {
        w.g.dir = side;
        w.g.posing = Some(("knock1", 1.));
    });
    play.wait(220.).await;
    play.with(|w| w.g.posing = Some(("knock2", 1.)));
    play.wait(120.).await;
    play.with(|w| party.borrow_mut().flip(true, w));
}

// Runs beside the prank, because the switch still slides away after its end.
async fn keep_going(play: Play, party: Rc<RefCell<Party>>) {
    while !party.borrow().over {
        play.with(|w| party.borrow_mut().go_on(w));
        next_frame().await;
    }
    let (lamp, side) = (party.borrow().lamp, party.borrow().side);
    let gone = party.borrow().place + side * OUT_OF_SIGHT;
    let from = play.node(lamp, |node| node.at.x).unwrap_or(gone);
    let start = play.now();
    while play.now() - start < SLIDE_MS {
        let k = slide(play.now() - start);
        play.node(lamp, |node| node.at.x = mix(from, gone, k));
        next_frame().await;
    }
    play.remove(lamp);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::goose::tests::{Paper, click, goose, middle, until};
    use crate::shell::{Beat, Cursor, Input, Look};
    use crate::{Goose, Moment};

    fn invited() -> Goose {
        let mut goose = goose(json!({ "helper": "booh" }));
        goose.input(Input::Poke("prank:party".into()));
        goose.step(16.);
        goose
    }

    fn switch(goose: &Goose) -> Option<Point> {
        goose.play.with(|w| w.stage.iter().find(|n| n.tap.is_some()).map(|n| n.bounds().center()))
    }

    fn dancing(goose: &Goose) -> bool {
        goose.play.with(|w| w.g.act == Act::Dance)
    }

    fn props(goose: &Goose) -> usize {
        goose.play.with(|w| w.stage.count(Kind::Prop))
    }

    fn busy(goose: &Goose) -> bool {
        goose.play.with(|w| w.errand.is_some())
    }

    fn tidy(goose: &Goose) -> bool {
        goose.play.with(|w| w.g.posing.is_none() && w.g.tilt == 0. && w.g.swell == Vec2::new(1., 1.))
    }

    #[test]
    fn he_turns_the_light_off_again_two_or_three_times_and_then_behaves() {
        let mut goose = invited();
        let mut rounds = 0;
        while until(&mut goose, |goose, _| dancing(goose) || !busy(goose)) && busy(&goose) {
            rounds += 1;
            assert_eq!(props(&goose), 2);
            for _ in 0..60 {
                goose.step(16.);
            }
            let at = switch(&goose).unwrap();
            click(&mut goose, at);
            assert!(!dancing(&goose) && tidy(&goose));
            assert_eq!(props(&goose), 1);
        }
        assert!((3..=4).contains(&rounds), "{rounds}");
        until(&mut goose, |goose, _| props(goose) == 0);
        assert_eq!(props(&goose), 0);
    }

    #[test]
    fn the_dark_room_is_one_glow_and_a_few_strokes() {
        let mut goose = invited();
        assert!(until(&mut goose, |goose, _| dancing(goose)));
        for _ in 0..90 {
            goose.step(16.);
        }
        let mut paper = Paper::default();
        goose.draw(&mut paper);
        assert_eq!(paper.glows, 1);
        assert!((40..110).contains(&paper.strokes), "{}", paper.strokes);
    }

    #[test]
    fn he_gets_tired_when_nobody_turns_on_the_light() {
        let mut goose = invited();
        assert!(until(&mut goose, |goose, _| dancing(goose)));
        let mut company = vec![];
        let start = goose.play.now();
        assert!(until(&mut goose, |goose, _| {
            let mut paper = Paper::default();
            goose.draw(&mut paper);
            assert_eq!(paper.open, 0);
            company.push(props(goose));
            !dancing(goose)
        }));
        assert!((goose.play.now() - start - STAMINA_MS).abs() < 100.);
        company.dedup();
        assert_eq!(company, [2, 4, 6, 1]);
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.bubble.is_some())));
        assert!(until(&mut goose, |goose, _| !busy(goose)));
        assert!(until(&mut goose, |goose, _| props(goose) == 0));
        assert!(tidy(&goose));
    }

    #[test]
    fn picking_him_up_ends_the_party() {
        let mut goose = invited();
        assert!(until(&mut goose, |goose, _| dancing(goose)));
        for _ in 0..600 {
            goose.step(16.);
        }
        assert_eq!(props(&goose), 4);
        let at = middle(&goose);
        goose.input(Input::Press(at));
        goose.input(Input::Pointer(at + Vec2::new(60., 0.), Look::Arrow));
        assert!(!busy(&goose) && tidy(&goose));
        assert_eq!((props(&goose), switch(&goose)), (1, None));
        assert!(goose.step(16.).contains(&Effect::Sound(Cue::Silence { ease: 0.01 })));
        for _ in 0..30 {
            goose.step(16.);
        }
        assert_eq!(props(&goose), 0);
    }

    #[test]
    fn the_switch_works_before_he_gets_there() {
        let mut goose = invited();
        for _ in 0..30 {
            goose.step(16.);
        }
        assert!(!dancing(&goose));
        let at = switch(&goose).unwrap();
        goose.input(Input::Pointer(at, Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Hand);
        click(&mut goose, at);
        assert!(dancing(&goose));
        for _ in 0..60 {
            goose.step(16.);
        }
        assert!(dancing(&goose));
    }

    #[test]
    fn the_band_picks_the_tune_up_where_it_stopped() {
        let mut goose = invited();
        let struck_up = |effects: &[Effect]| {
            effects.iter().find_map(|e| if let Effect::Sound(Cue::Band { from, .. }) = e { Some(*from) } else { None })
        };
        assert!(until(&mut goose, |_, effects| struck_up(effects) == Some(0.)));
        goose.input(Input::Band(Some(Beat { beat: 20., second: 10. })));
        goose.step(16.);
        let at = switch(&goose).unwrap();
        click(&mut goose, at);
        goose.input(Input::Band(None));
        assert!(until(&mut goose, |_, effects| struck_up(effects) == Some(10.)));
    }

    #[test]
    fn the_band_stops_at_night_too() {
        let mut goose = invited();
        assert!(until(&mut goose, |goose, _| dancing(goose)));
        goose.play.with(|w| {
            w.settings.night = true;
            w.moment = Moment { minute: 23 * 60, ..w.moment };
        });
        goose.play.drop_everything();
        assert!(goose.step(16.).contains(&Effect::Sound(Cue::Silence { ease: 0.01 })));
    }

    #[test]
    fn turning_round_shows_every_side_of_him() {
        let mut sides = vec![];
        for i in 0..130 {
            let step = dance(2. * PHRASE + f64::from(i) / 100., 0., 1920.);
            assert!(step.width >= 1. && step.dir.abs() == 1.);
            if sides.last() != Some(&(step.pose, step.dir)) {
                sides.push((step.pose, step.dir));
            }
        }
        let round = [("idle", 1.), ("side", 1.), ("rear", 1.), ("back", 1.), ("rear", -1.), ("side", -1.), ("idle", -1.), ("front", 1.)];
        assert_eq!(sides[..8], round);
        assert_eq!(sides[8..], [("idle", 1.)]);
    }

    #[test]
    fn less_motion_means_no_confetti() {
        let confetti = |calm: bool| {
            goose(json!({ "helper": "booh" })).play.with(|w| {
                (w.calm, w.dt) = (calm, 0.016);
                let mut room = Room::new(7.9, w);
                room.go_on(8., Point::new(900., 600.), w);
                (room.notes.len(), room.confetti.len())
            })
        };
        assert_eq!(confetti(false), (1, 140));
        assert_eq!(confetti(true), (1, 0));
    }
}
