//! How the two of them stand, walk and look.

use kurbo::{Affine, BezPath, Circle, Ellipse, Point, Rect, Shape, Size, Vec2};
use peniko::Color;

use crate::art::rgb;
use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::motion::{along, bezier, ease, ease_in_out, ease_out, mix, part, to_and_fro, wave};
use crate::raccoon::{self, Puppet};
use crate::settings::Helper;
use crate::sound::Mouth;
use crate::stage::Id;
use crate::world::World;

/// Pixels covered by one full walk cycle, so the feet do not slide.
pub(crate) const STRIDE: f64 = 55.;
/// Prints left in the mud on her feet.
pub(crate) const MUD: f64 = 26.;
/// When the beak shuts after it went down.
pub(crate) const SNAP_MS: f64 = 220.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Act {
    #[default]
    Idle,
    Walk,
    Honk,
    Peck,
    Reach,
    Snap,
    Sleep,
    Shake,
    Lay,
    Carried,
    Ask,
    Giggle,
    Dance,
    Inhale,
    Bellow,
    Unwind,
}

/// Columns of the row with the single poses.
pub(crate) mod pose {
    pub const IDLE: u32 = 0;
    pub const BLINK: u32 = 1;
    pub const HONK: u32 = 2;
    pub const PECK_DOWN: u32 = 3;
    pub const PECK_GROUND: u32 = 4;
    pub const HISS: u32 = 5;
    pub const STRAIN: u32 = 7;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facing {
    Toward,
    Away,
}

/// Where a picture shows him, and the one it fades in over.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub now: &'static str,
    pub was: &'static str,
    pub since: f64,
    pub ms: f64,
}

impl Pose {
    pub fn still(now: &'static str) -> Self {
        Self { now, was: now, since: 0., ms: 0. }
    }

    // The new picture covers the old one before that goes, so he never turns see-through.
    pub fn show(&mut self, next: &'static str, now: f64, cut: bool, talking: bool) {
        if self.now == next {
            return;
        }
        let both = |start: &str| self.now.starts_with(start) && next.starts_with(start);
        // In armour the lance sits elsewhere in every picture, so a fade would show two of them.
        let armour = [self.now, next].iter().any(|p| matches!(*p, "armour" | "charge"));
        self.ms = if cut || armour {
            0.
        } else if both("knock") {
            40.
        } else if both("fly") || talking {
            110.
        } else {
            320.
        };
        (self.was, self.now, self.since) = (self.now, next, now);
    }
}

pub(crate) struct Body {
    /// The corner of her frame.
    pub at: Point,
    /// 1 looks to the right, -1 to the left.
    pub dir: f64,
    pub heading: f64,
    pub target: Option<Point>,
    pub arrived: bool,
    /// How long she stands around before the next idea.
    pub pause: f64,
    pub act: Act,
    pub since: f64,
    pub until: Option<f64>,
    pub walked: f64,
    pub size: f64,
    pub col: u32,
    pub row: u32,
    /// Which picture of the walk towards or away from you she shows.
    pub turn: Option<u32>,
    pub mud: f64,
    pub hanging: bool,
    pub approaching: Option<Facing>,
    /// Facing the screen, to knock on the glass.
    pub front: bool,
    /// Leaning in to the glass until then.
    pub leaning_in: f64,
    pub swimming: bool,
    /// How red with fury she is, from 0 to 1.
    pub furious: f64,
    /// Extra growth on top of the size, sideways and up.
    pub swell: Vec2,
    /// How far he is turned over, in degrees.
    pub tilt: f64,
    pub armoured: bool,
    pub helmet: bool,
    /// A picture a prank insists on.
    pub posing: Option<(&'static str, f64)>,
    pub pose: Pose,
    pub puppet: Puppet,
    pub hidden: bool,
    /// How much of her is there while she vanishes or returns.
    pub veil: f64,
    /// When something made her jump.
    pub startled: f64,
    /// When a shiver ran through her.
    pub shivered: f64,
}

impl Body {
    pub fn new(at: Point) -> Self {
        Self {
            at,
            dir: 1.,
            heading: 0.,
            target: None,
            arrived: false,
            pause: 1500.,
            act: Act::Idle,
            since: 0.,
            until: None,
            walked: 0.,
            size: 1.,
            col: pose::IDLE,
            row: 2,
            turn: None,
            mud: 0.,
            hanging: false,
            approaching: None,
            front: false,
            leaning_in: 0.,
            swimming: false,
            furious: 0.,
            swell: Vec2::new(1., 1.),
            tilt: 0.,
            armoured: false,
            helmet: false,
            posing: None,
            pose: Pose::still("idle"),
            puppet: Puppet::default(),
            hidden: false,
            veil: 1.,
            startled: f64::MIN,
            shivered: f64::MIN,
        }
    }
}

pub(crate) fn frame_of(who: Helper) -> Size {
    match who {
        Helper::Goose => Size::new(138., 150.),
        Helper::Booh => Size::new(80., 112.),
        Helper::Raccoon => raccoon::FRAME,
    }
}

// The upper half of the beak and the point where it holds things, with the beak up and down.
type Beak = ([f64; 2], &'static [[f64; 2]]);
const UP: Beak = (
    [128., 77.],
    &[
        [116.5, 74.6],
        [119.3, 70.6],
        [120., 66.2],
        [125., 66.],
        [128., 69.6],
        [132., 72.2],
        [136., 74.2],
        [137., 76.5],
        [136., 78.6],
        [131., 77.9],
        [125.5, 76.6],
    ],
);
const DOWN: Beak = (
    [116., 88.],
    &[[109., 76.8], [113.4, 76.4], [117.7, 72.5], [122.2, 74.], [122.6, 80.], [125., 91.], [122.5, 94.2], [119.5, 91.], [110., 80.6]],
);
/// How far below the beak on the ground sits, compared to the one on its way there.
const TO_THE_GROUND: f64 = 50.;
/// The grip with the beak down, from the corner of her frame.
const REACH: Point = Point::new(DOWN.0[0], DOWN.0[1]);
const LEVEL: f64 = UP.0[1];
// How far the beak moves in each walking frame.
const NOD: [[f64; 2]; 8] = [[0., 0.], [0.7, 2.6], [0., 0.], [-1.2, -3.], [-1.6, -3.4], [-2.4, -2.8], [-1.6, -2.8], [-0.4, -1.3]];

// Sir Booh from all sides, starting at the front. Past his back the pictures come mirrored.
const SIDES: [&str; 8] = ["front", "idle", "side", "rear", "back", "rear", "side", "idle"];

pub(crate) fn turned(turns: f64) -> (&'static str, f64) {
    let side = (turns.rem_euclid(1.) * SIDES.len() as f64).round() as usize % SIDES.len();
    (SIDES[side], if side > 4 { -1. } else { 1. })
}

// The tantrum in 40 pictures from the sixth row on: head back, out with the honk, and back to standing.
fn tween(first: u32, count: u32, k: f64) -> (u32, u32) {
    let i = first + ((k * f64::from(count)) as u32).min(count - 1);
    (i & 7, 5 + (i >> 3))
}

impl World {
    pub(crate) fn width(&self) -> f64 {
        self.frame().width
    }

    pub(crate) fn height(&self) -> f64 {
        self.frame().height
    }

    pub(crate) fn frame(&self) -> Size {
        frame_of(self.who.unwrap_or(Helper::Goose))
    }

    pub(crate) fn middle(&self) -> f64 {
        self.g.at.x + self.width() / 2.
    }

    pub(crate) fn act(&mut self, act: Act, ms: Option<f64>) {
        if self.g.act != act {
            self.g.act = act;
            self.g.since = self.now;
        }
        self.g.until = ms.map(|ms| self.now + ms);
    }

    // The sprite flips around the feet, which sit left of its middle.
    pub(crate) fn art_left(&self) -> f64 {
        art_left(self.who.unwrap_or(Helper::Goose), self.g.at.x, self.g.dir)
    }

    /// Screen position of a point in her drawing, whichever way she faces.
    pub(crate) fn across(&self, x: f64) -> f64 {
        if self.g.dir > 0. { self.g.at.x + x } else { self.art_left() + self.width() - x }
    }

    /// Where she closes her beak, or he his hands, on something at the height of the head.
    pub(crate) fn reach(&self) -> Point {
        if self.who == Some(Helper::Raccoon) { raccoon::REACH } else { REACH }
    }

    /// The same for something on the ground.
    pub(crate) fn reach_low(&self) -> Point {
        if self.who == Some(Helper::Raccoon) { raccoon::REACH_LOW } else { REACH + Vec2::new(0., TO_THE_GROUND) }
    }

    /// How far a point of the frame is from its left edge once the figure looks to that side.
    pub(crate) fn ahead(&self, at: Point, dir: f64) -> f64 {
        let whole = if self.who == Some(Helper::Raccoon) { 2. * raccoon::FEET.x } else { self.width() * 0.84 };
        if dir > 0. { at.x } else { whole - at.x }
    }

    /// Where a point of the frame is on the screen.
    pub(crate) fn spot(&self, at: Point) -> Point {
        Point::new(self.g.at.x + self.ahead(at, self.g.dir), self.g.at.y + at.y)
    }

    /// Where she holds things: between the halves of her beak, or in his hand.
    pub(crate) fn beak(&self) -> Point {
        let g = &self.g;
        match self.who {
            Some(Helper::Booh) => return Point::new(self.middle() + g.dir * 34., g.at.y + 56. + self.floating()),
            Some(Helper::Raccoon) => return self.spot(g.puppet.grip()),
            _ => {}
        }
        let (([x, y], _), nod) = beak_in(g.col, g.row);
        Point::new(self.across(x + nod.x), g.at.y + y + nod.y)
    }

    pub(crate) fn floating(&self) -> f64 {
        -9. * ease_in_out(to_and_fro(self.now, 1400.))
    }

    // Walking mostly up or down the screen, she shows her front or her back.
    pub(crate) fn facing(&self) -> Option<Facing> {
        let g = &self.g;
        if g.approaching.is_some() {
            return g.approaching;
        }
        if g.act != Act::Walk || (self.is_goose() && g.row != 0) || g.hanging || self.rampage() {
            return None;
        }
        let down = g.heading.sin();
        if down > 0.82 {
            Some(Facing::Toward)
        } else if down < -0.82 {
            Some(Facing::Away)
        } else {
            None
        }
    }

    fn picture_of_her(&self) -> (u32, u32) {
        let g = &self.g;
        let age = self.now - g.since;
        let errand = self.errand.as_ref();
        let has = |f: fn(&crate::mind::Errand) -> bool| errand.is_some_and(f);
        if g.swimming {
            return (pose::IDLE, 2);
        }
        if g.act == Act::Carried {
            return (pose::HISS + u32::from(crate::motion::beat(self.now, 160.)), 2);
        }
        match errand.and_then(|e| e.peek) {
            Some(crate::mind::Peek::Side) => return (0, 1),
            Some(crate::mind::Peek::Below) => return (if g.act == Act::Honk { pose::HONK } else { pose::IDLE }, 2),
            None => {}
        }
        let row = if self.rampage() || has(|e| e.knife) { 3 } else { u32::from(has(|e| e.held.is_some() || e.pointer || e.shoving)) };
        match g.act {
            // At full charge the true stride would flicker, so the legs take longer steps.
            Act::Walk => {
                let stride = if self.rampage() { STRIDE * 2.5 } else { STRIDE };
                ((g.walked / stride * 8.).floor() as i64 as u32 & 7, row)
            }
            Act::Reach => (if (90. ..=390.).contains(&age) { pose::PECK_GROUND } else { pose::PECK_DOWN }, 2),
            // The beak stays open until it shuts on the pointer.
            Act::Snap => (if age < SNAP_MS { pose::HONK } else { pose::PECK_DOWN }, 2),
            _ if self.rampage() => (2, row),
            _ if row > 0 => (0, row),
            Act::Sleep => (3, 4),
            Act::Shake => (4, 4),
            Act::Lay => (pose::STRAIN, 2),
            Act::Honk => (pose::HONK, 2),
            Act::Inhale => tween(0, 24, age / 1150.),
            Act::Bellow => tween(24, 6, age / 200.),
            Act::Unwind => tween(30, 10, age / 500.),
            Act::Peck => {
                let up = age < 150. || age > 1150. || (age > 550. && age < 700.);
                (if up { pose::PECK_DOWN } else { pose::PECK_GROUND }, 2)
            }
            _ => (if self.now % 3700. < 140. { pose::BLINK } else { pose::IDLE }, 2),
        }
    }

    // Two turns on the spot, from the picture he stands in back to it.
    fn pirouette(&self) -> Option<(&'static str, f64)> {
        if self.g.act != Act::Peck {
            return None;
        }
        let k = (((self.now - self.g.since) / 1600. - 0.12) / 0.7).clamp(0., 1.);
        Some(turned(1. / SIDES.len() as f64 + 2. * k * k * (3. - 2. * k)))
    }

    fn picture_of_him(&self) -> &'static str {
        let g = &self.g;
        let two = |ms, a, b| if crate::motion::beat(self.now, ms) { b } else { a };
        let errand = self.errand.as_ref();
        if g.front {
            return if self.now < g.leaning_in { "knock2" } else { "knock1" };
        }
        if g.armoured {
            return if g.act == Act::Walk { "charge" } else { "armour" };
        }
        if g.act == Act::Carried {
            return two(180., "held1", "held2");
        }
        if let Some(e) = errand {
            if e.peek.is_some() {
                return if g.act == Act::Honk { "wave" } else { "idle" };
            }
            if e.waiting && g.act != Act::Walk {
                return if self.now % 4200. < 2700. { "wave" } else { "idle" };
            }
            if e.held.is_some() {
                return "carry";
            }
        }
        match self.mouth() {
            Some(Mouth::Boo) => return "boo",
            Some(Mouth::Laugh) => return "giggle",
            Some(Mouth::Talk) => return two(160., "idle", "boo"),
            None => {}
        }
        if self.rampage() {
            return "angry";
        }
        match (self.facing(), g.act) {
            (Some(Facing::Away), _) => "back",
            (Some(Facing::Toward), _) => "idle",
            (None, Act::Walk) => two(220., "fly1", "fly2"),
            (None, Act::Honk) => "boo",
            (None, Act::Ask) => "wave",
            (None, Act::Giggle) => "giggle",
            _ => {
                if self.now % 4300. < 150. {
                    "blink"
                } else {
                    "idle"
                }
            }
        }
    }

    /// Picks the picture for this moment and makes the noises that go with the steps.
    pub(crate) fn show_her(&mut self, dt: f64) {
        let step = dt / 600.;
        self.g.veil = (self.g.veil + if self.g.hidden { -step } else { step }).clamp(0., 1.);
        if self.who == Some(Helper::Raccoon) {
            return self.move_raccoon(dt);
        }
        if !self.is_goose() {
            let spin = self.pirouette();
            let next = self.g.posing.map(|(pose, _)| pose).or(spin.map(|(pose, _)| pose)).unwrap_or_else(|| self.picture_of_him());
            let cut = matches!(self.g.act, Act::Dance | Act::Peck);
            let talking = self.mouth() == Some(Mouth::Talk);
            self.g.pose.show(next, self.now, cut, talking);
            let wind = if self.g.act != Act::Walk {
                0.
            } else if self.rampage() {
                2.2
            } else {
                1.
            };
            self.hum("wind", wind, 0.4);
            return;
        }
        let (col, row) = self.picture_of_her();
        let was = (self.g.col, self.g.row);
        if (col, row) == (pose::PECK_GROUND, 2) && was != (pose::PECK_GROUND, 2) {
            self.sound("peck");
        }
        if self.g.act == Act::Walk && col != was.0 {
            if col % 4 == 0 {
                self.take_of("step", 4, 0.5);
            }
            if self.g.mud > 0. && !self.g.hanging {
                self.leave_print(col);
            }
        }
        (self.g.col, self.g.row) = (col, row);
        let turn = self.facing().map(|facing| {
            let step = (self.g.walked / STRIDE * 4.).floor() as i64 as u32 & 3;
            step + if facing == Facing::Away { 4 } else { 0 }
        });
        // Her steps on the way to the glass and back, where she does not count as walking.
        if self.g.approaching.is_some() && turn != self.g.turn && turn.is_some_and(|t| t % 2 == 0) {
            self.take_of("step", 4, 0.5);
        }
        self.g.turn = turn;
    }

    /// Puts what she holds into her beak or his hand.
    pub(crate) fn hold(&mut self, id: Id) {
        use crate::stage::Kind;
        let at = self.beak();
        let (dir, now) = (self.g.dir, self.now);
        let step = wave(self.g.walked / STRIDE);
        let level = if self.is_goose() { self.g.at.y + LEVEL } else { at.y };
        let Some(node) = self.stage.get_mut(id) else { return };
        // Paper is heavy and slides along the floor, it does not follow the nodding head.
        if node.kind == Kind::Scrap {
            node.at = Point::new(at.x - if dir > 0. { 4. } else { node.size.width - 4. }, level - node.size.height * PINCH);
            node.turn = 0.;
            return;
        }
        if node.kind == Kind::Prop {
            node.at = at - node.pivot.to_vec2();
            node.scale.x = node.scale.x.abs() * dir;
            return;
        }
        let (grip, turn) = match node.kind {
            Kind::Pointer => ((node.size.width * 0.6, if node.size.width == 20. { 24. } else { 26. }), 203. + 16. * (now / 150.).sin()),
            Kind::Crayon => ((8., 12.), -14.),
            Kind::Can => ((6., 30.), dir * -70.),
            // The duck hangs from the back of its head and looks where she looks.
            Kind::Duck => ((27., 6.), dir * 4. * step),
            _ => ((stick_end(dir), 21.), dir * (3. * step - 8.)),
        };
        node.scale.x = if node.kind == Kind::Duck { dir } else { 1. };
        node.pivot = grip.into();
        node.at = at - node.pivot.to_vec2();
        node.turn = turn;
    }

    pub(crate) fn draw_her(&self, c: &mut dyn Canvas) {
        let Some(who) = self.who else { return };
        let g = &self.g;
        let jump = part(self.now - g.startled, 280.);
        let up = if jump < 0.5 { -32. * ease_out(jump * 2.) / 2. } else { -16. * (1. - ease_out(jump * 2. - 1.)) };
        c.begin(Group::Move(Affine::translate(g.at.to_vec2() + Vec2::new(0., up))));
        c.begin(Group::Fade(ease(g.veil)));
        match who {
            Helper::Goose => self.draw_goose(c),
            Helper::Booh => self.draw_booh(c),
            Helper::Raccoon => self.draw_raccoon(c),
        }
        c.end();
        c.end();
    }

    fn draw_goose(&self, c: &mut dyn Canvas) {
        let g = &self.g;
        let age = self.now - g.since;
        let mut feet = Point::new(138. * 0.42, 150.);
        let (mut shift, mut turn, mut squash) = (Vec2::ZERO, 0., Vec2::new(1., 1.));
        match g.act {
            Act::Shake => turn = mix(-3., 3., to_and_fro(age, 120.)),
            Act::Sleep => {
                feet.x = 69.;
                let k = ease_in_out(to_and_fro(age, 1500.));
                squash = Vec2::new(mix(1., 1.02, k), mix(1., 0.97, k));
            }
            Act::Lay => {
                let k = part(age, 1100.);
                let sides = [(0., 0.), (0.25, -1.5), (0.35, 1.5), (0.45, -1.5), (0.55, 1.5), (0.65, -1.5), (0.75, 1.5), (1., 0.)];
                shift = Vec2::new(along(&sides, k, ease_in_out), along(&[(0., 0.), (0.25, 7.), (0.75, 7.), (1., 0.)], k, ease_in_out));
            }
            Act::Bellow if age > 200. => {
                let k = to_and_fro(age - 200., 80.);
                shift = Vec2::new(mix(-1., 1.5, k), k);
            }
            _ => {}
        }
        let shiver = self.now - g.shivered;
        if shiver < 800. {
            let k = shiver / 800.;
            shift += Vec2::new(1., -2.) * along(&[(0., 0.), (0.5, 1.), (1., 0.)], k, ease_in_out);
            turn += along(&[(0., -2.), (0.5, 2.), (1., 0.)], k, ease_in_out);
        }
        if g.swimming {
            shift.y += 34.;
            turn += 3. * ease_in_out(to_and_fro(self.now, 1100.));
        }
        let whole = Rect::new(0., 0., 138., 150.);
        let flip = Vec2::new(g.dir * g.size * squash.x * g.swell.x, if g.hanging { -1. } else { g.size * squash.y } * g.swell.y);
        if g.front {
            feet.x = 69.;
        }
        c.begin(Group::Move(
            Affine::translate(shift + feet.to_vec2())
                * Affine::rotate(turn.to_radians())
                * Affine::scale_non_uniform(flip.x, flip.y)
                * Affine::translate(-feet.to_vec2()),
        ));
        if g.front {
            let near = self.now < g.leaning_in;
            let (name, k) = if near { ("props/goose-knock", 1.3) } else { ("props/goose-front", 1.) };
            let (w, h) = (141. * 206. / 423. * k, 141. * k);
            c.picture(&Picture::of(name), WHOLE, Rect::new(69. - w / 2., 150. - h, 69. + w / 2., 150.), Tint::None);
            crate::pranks::hats::on_her(self, c);
            c.end();
            return;
        }
        let (sheet, part) = match g.turn {
            Some(turn) => (Picture::of("props/goose-turn"), Rect::new(f64::from(turn) / 8., 0., f64::from(turn + 1) / 8., 1.)),
            None => (Picture::of("goose"), cell(g.col, g.row)),
        };
        if g.swimming {
            c.begin(Group::Clip(Rect::new(-20., -20., 158., 150. * 0.67).to_path(0.1)));
        }
        reddened(g.furious, c, |tint, c| c.picture(&sheet, part, whole, tint));
        // The feet once more, as dark as the mud she stepped in.
        if g.mud > 0. && !g.swimming {
            let h = 21. / 150.;
            c.begin(Group::Fade(g.mud / MUD));
            c.picture(
                &sheet,
                Rect::new(part.x0, part.y1 - part.height() * h, part.x1, part.y1),
                Rect::new(0., 129., 138., 150.),
                Tint::Muddy,
            );
            c.end();
        }
        if g.swimming {
            c.end();
        }
        crate::pranks::hats::on_her(self, c);
        c.end();
    }

    /// The upper half of the beak once more, or his arm in front, over whatever is held.
    pub(crate) fn draw_jaw(&self, c: &mut dyn Canvas) {
        if self.errand.as_ref().is_none_or(|e| e.held.is_none()) {
            return;
        }
        match self.who {
            Some(Helper::Goose) => {}
            Some(Helper::Raccoon) => return self.draw_near_arm(c),
            _ => return,
        }
        let feet = Vec2::new(138. * 0.42, 150.);
        let g = &self.g;
        c.begin(Group::Move(
            Affine::translate(g.at.to_vec2() + feet) * Affine::scale_non_uniform(g.dir * g.size, g.size) * Affine::translate(-feet),
        ));
        draw_upper_beak(g.col, g.row, c);
        c.end();
    }

    fn draw_booh(&self, c: &mut dyn Canvas) {
        let g = &self.g;
        let age = self.now - g.since;
        let peeks = self.errand.as_ref().and_then(|e| e.peek) == Some(crate::mind::Peek::Side);
        if !peeks && g.act != Act::Dance {
            ghost_shade(self.now, c);
        }
        let mut centre = Point::new(40., 56.);
        let (mut shift, mut turn, mut squash) = (Vec2::new(0., self.floating()), 0., Vec2::new(1., 1.));
        match g.act {
            Act::Peck => {
                let k = part(age, 1600.);
                let curve = |x| bezier(0.4, 0., 0.2, 1., x);
                shift.y = along(&[(0., 0.), (0.14, 6.), (0.5, -46.), (0.8, -30.), (0.92, 4.), (1., 0.)], k, curve);
                squash.x = along(&[(0., 1.), (0.14, 1.08), (0.5, 1.06), (0.8, 1.), (0.92, 1.1), (1., 1.)], k, curve);
                squash.y = along(&[(0., 1.), (0.14, 0.9), (0.5, 1.06), (0.8, 1.), (0.92, 0.9), (1., 1.)], k, curve);
                sparkle(k, c);
            }
            Act::Carried => (shift.y, turn) = (0., mix(-8., 8., ease_in_out(to_and_fro(age, 300.)))),
            Act::Giggle => shift.y = 3. * ease_in_out(to_and_fro(age, 160.)),
            Act::Dance => (shift.y, centre.y, turn) = (0., 112. * 0.88, g.tilt),
            _ => {}
        }
        if peeks {
            turn = g.dir * 36.;
        }
        if g.approaching.is_some() {
            shift.y = 0.;
            turn = mix(-4., 4., ease_in_out(to_and_fro(self.now, 500.)));
        }
        if self.now < g.leaning_in {
            shift.y += 4.;
            squash = Vec2::new(1.18, 1.18);
        }
        // He waves with the arm behind him, so he leans in the other way round.
        let flip = if peeks { -1. } else { g.posing.map(|(_, dir)| dir).or(self.pirouette().map(|(_, dir)| dir)).unwrap_or(1.) };
        let grown = Affine::scale_non_uniform(
            g.dir * g.size * flip * squash.x * g.swell.x,
            if g.hanging { -1. } else { g.size } * squash.y * g.swell.y,
        );
        c.begin(Group::Move(
            Affine::translate(shift + centre.to_vec2()) * Affine::rotate(turn.to_radians()) * grown * Affine::translate(-centre.to_vec2()),
        ));
        draw_ghost(&g.pose, self.now, crate::pranks::hats::cut(self, Helper::Booh), c);
        crate::pranks::hats::on_him(self, c);
        c.end();
    }
}

/// Draws a picture of hers as it is and, the redder she is, over that the furious one.
pub(crate) fn reddened(red: f64, c: &mut dyn Canvas, draw: impl Fn(Tint, &mut dyn Canvas)) {
    if red < 1. {
        draw(Tint::None, c);
    }
    if red > 0. {
        c.begin(Group::Fade(red));
        draw(Tint::Furious, c);
        c.end();
    }
}

pub(crate) const WHOLE: Rect = Rect::new(0., 0., 1., 1.);

/// Where paper is held: by the rim of its near edge.
pub(crate) const PINCH: f64 = 0.45;

/// A stick is held near its end.
pub(crate) fn stick_end(dir: f64) -> f64 {
    if dir > 0. { 26. } else { 102. }
}

/// One picture of the sheet, in parts of the whole.
pub(crate) fn cell(col: u32, row: u32) -> Rect {
    let (x, y) = (f64::from(col) / 8., f64::from(row) / 10.);
    Rect::new(x, y, x + 1. / 8., y + 1. / 10.)
}

pub(crate) fn art_left(who: Helper, x: f64, dir: f64) -> f64 {
    match who {
        Helper::Goose if dir < 0. => x - 138. * 0.16,
        Helper::Raccoon if dir < 0. => x - (raccoon::FRAME.width - 2. * raccoon::FEET.x),
        _ => x,
    }
}

/// A picture of her as she stands on the sheet, for whoever only looks like her.
pub(crate) fn draw_sprite(col: u32, row: u32, dir: f64, c: &mut dyn Canvas) {
    let feet = Vec2::new(138. * 0.42, 0.);
    c.begin(Group::Move(Affine::translate(feet) * Affine::scale_non_uniform(dir, 1.) * Affine::translate(-feet)));
    c.picture(&Picture::of("goose"), cell(col, row), Rect::new(0., 0., 138., 150.), Tint::None);
    c.end();
}

fn beak_in(col: u32, row: u32) -> (Beak, Vec2) {
    match (row, col) {
        (2, pose::PECK_DOWN) => (DOWN, Vec2::ZERO),
        (2, pose::PECK_GROUND) => (DOWN, Vec2::new(0., TO_THE_GROUND)),
        _ => {
            let [x, y] = NOD[if row == 1 { col as usize } else { 0 }];
            (UP, Vec2::new(x, y))
        }
    }
}

/// Where she holds something in one of her pictures.
pub(crate) fn grip_in(col: u32, row: u32) -> Point {
    let (([x, y], _), nod) = beak_in(col, row);
    Point::new(x, y) + nod
}

/// The upper half of her beak, which goes over whatever is between the two.
pub(crate) fn draw_upper_beak(col: u32, row: u32, c: &mut dyn Canvas) {
    let ((_, upper), nod) = beak_in(col, row);
    let mut clip = BezPath::new();
    for (i, [x, y]) in upper.iter().enumerate() {
        let at = Point::new(*x, *y) + nod;
        if i == 0 { clip.move_to(at) } else { clip.line_to(at) }
    }
    clip.close_path();
    c.begin(Group::Clip(clip));
    c.picture(&Picture::of("goose"), cell(col, row), Rect::new(0., 0., 138., 150.), Tint::None);
    c.end();
}

/// The shadow below him, which shrinks while he floats up.
pub(crate) fn ghost_shade(now: f64, c: &mut dyn Canvas) {
    let k = ease_in_out(to_and_fro(now, 1400.));
    let r = mix(1., 0.8, k);
    let shade = Color::BLACK.with_alpha((0.14 * mix(1., 0.6, k)) as f32);
    c.fill(&Ellipse::new((40., 118.5), (22. * r, 3.5 * r), 0.).to_path(0.1), &shade.into());
}

/// Draws Sir Booh into a box of 80 by 112.
pub(crate) fn draw_ghost(pose: &Pose, now: f64, hatted: bool, c: &mut dyn Canvas) {
    let k = if pose.ms > 0. { ease_out(part(now - pose.since, pose.ms)) } else { 1. };
    if k < 1. {
        ghost_picture(pose.was, now, hatted, c);
        c.begin(Group::Fade(k));
    }
    ghost_picture(pose.now, now, hatted, c);
    if k < 1. {
        c.end();
    }
}

fn ghost_picture(name: &'static str, now: f64, hatted: bool, c: &mut dyn Canvas) {
    let (into, part) = match name {
        "idle" | "back" => (Rect::new(0., 0., 80., 112.), WHOLE),
        // One swing of the arm in twelve pictures side by side.
        "wave" => {
            let i = (to_and_fro(now, 420.) * 12.).floor().min(11.);
            (Rect::new(-12.3, 0., 80.5, 112.), Rect::new(i / 12., 0., (i + 1.) / 12., 1.))
        }
        "armour" => (Rect::new(-18., -18., 79., 112.), WHOLE),
        "charge" => (Rect::new(-16., -12., 115., 112.), WHOLE),
        _ => (Rect::new(-41., -30., 122., 133.), WHOLE),
    };
    let file = Picture::Ours(format!("booh/{}", if name == "wave" { "waving" } else { name }).into());
    // A hat takes the place of his halo.
    let halo = match name {
        _ if !hatted => 0.,
        "idle" | "back" | "wave" => 0.117,
        "fly1" | "fly2" => 0.27,
        "carry" => 0.292,
        "armour" | "charge" => 0.,
        _ => 0.266,
    };
    let cut = |r: Rect| Rect::new(r.x0, r.y0 + r.height() * halo, r.x1, r.y1);
    c.picture(&file, cut(part), cut(into), Tint::None);
}

fn sparkle(k: f64, c: &mut dyn Canvas) {
    let alpha = if k < 0.35 { k / 0.35 } else { 1. - (k - 0.35) / 0.65 };
    let (grow, turn) = (mix(0.2, 1.9, ease_out(k)), 200. * ease_out(k));
    c.begin(Group::Move(Affine::translate((40.5, 51.)) * Affine::rotate(f64::to_radians(turn)) * Affine::scale(grow)));
    c.begin(Group::Fade(alpha.clamp(0., 1.)));
    c.fill(&Circle::new((0., 0.), 3.5).to_path(0.1), &rgb(0xfff7c2).into());
    for i in 0..8 {
        let at = Vec2::from_angle(f64::from(i) * std::f64::consts::FRAC_PI_4) * 44.;
        c.fill(&Circle::new(at.to_point(), 3.5).to_path(0.1), &rgb(if i % 2 == 0 { 0xffe36b } else { 0xffffff }).into());
    }
    c.end();
    c.end();
}
