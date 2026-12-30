//! The raccoon. His bodies are painted in one piece with their legs, head, tail and arms are laid on them.
//! He walks on all fours and stands up for whatever needs hands.

use std::borrow::Cow;
use std::f64::consts::FRAC_PI_2;

use kurbo::{Affine, BezPath, Circle, Point, Rect, Shape, Size, Stroke, Vec2};

use crate::art::{SHADE, rgb};
use crate::canvas::{Canvas, Group, Picture, Tint};
use crate::figure::{Act, Facing, SNAP_MS, WHOLE};
use crate::mind::Peek;
use crate::motion::{beat, ease_in_out, mix, part as share, to_and_fro, wave};
use crate::pranks::hats;
use crate::pranks::loot::{paint, size_of};
use crate::puppet::{Bent, Limb, Part};
use crate::world::World;

pub(crate) const FRAME: Size = Size::new(112., 136.);
/// The middle of him, on the ground.
pub(crate) const FEET: Point = Point::new(52., 136.);
/// Pixels covered by one full cycle of his steps on all fours, upright, and while he pushes.
pub(crate) const TROT: f64 = 54.;
const STEP: f64 = 80.;
const SHOVE: f64 = 41.;

/// Where his hands close on something at the height of his chest, and on the ground.
pub(crate) const REACH: Point = Point::new(88., 74.);
pub(crate) const REACH_LOW: Point = Point::new(86., 111.);
/// Where his palms are when he pushes against something.
pub(crate) const PUSH: Point = Point::new(101., 76.);

const fn part(picture: &'static str, size: [f64; 2], root: [f64; 2], tip: [f64; 2]) -> Part {
    Part { picture, size: Size::new(size[0], size[1]), root: Point::new(root[0], root[1]), tip: Point::new(tip[0], tip[1]) }
}

/// Everything he is put together from.
const PARTS: [&str; 51] = [
    "raccoon/arm-fist",
    "raccoon/arm-open",
    "raccoon/arm-point",
    "raccoon/arm-push",
    "raccoon/arm-upper",
    "raccoon/back-stand",
    "raccoon/back-step",
    "raccoon/crouch",
    "raccoon/curled",
    "raccoon/dangle",
    "raccoon/edge-1",
    "raccoon/edge-2",
    "raccoon/edge-3",
    "raccoon/faces-angry",
    "raccoon/faces-back",
    "raccoon/faces-blink",
    "raccoon/faces-calm",
    "raccoon/faces-grin",
    "raccoon/faces-shout",
    "raccoon/faces-squash",
    "raccoon/faces-wow",
    "raccoon/fours",
    "raccoon/fours-1",
    "raccoon/fours-3",
    "raccoon/fours-4",
    "raccoon/fours-5",
    "raccoon/fours-6",
    "raccoon/front-glass",
    "raccoon/front-reach",
    "raccoon/front-stand",
    "raccoon/front-step",
    "raccoon/front-wave1",
    "raccoon/front-wave2",
    "raccoon/heads-angry",
    "raccoon/heads-blink",
    "raccoon/heads-calm",
    "raccoon/heads-grin",
    "raccoon/heads-shout",
    "raccoon/heads-sleep",
    "raccoon/heads-sniff",
    "raccoon/heads-wow",
    "raccoon/pass-far",
    "raccoon/push-1",
    "raccoon/push-2",
    "raccoon/push-3",
    "raccoon/sit",
    "raccoon/stand",
    "raccoon/step-far",
    "raccoon/step-near",
    "raccoon/stoop",
    "raccoon/tail",
];

const ARM_UPPER: Part = part("raccoon/arm-upper", [15.3, 27.6], [7.7, 7.2], [7.1, 21.5]);
const ARM_OPEN: Part = part("raccoon/arm-open", [14.9, 40.7], [8.3, 5.3], [8.6, 34.2]);
const ARM_FIST: Part = part("raccoon/arm-fist", [14.9, 37.7], [8.4, 5.3], [10.5, 33.1]);
const ARM_POINT: Part = part("raccoon/arm-point", [15., 42.], [8.4, 5.5], [10.8, 40.7]);
const ARM_PUSH: Part = part("raccoon/arm-push", [25.3, 16.8], [4.5, 12.8], [23.5, 6.1]);
const TAIL: Part = part("raccoon/tail", [63.3, 29.], [58.9, 12.2], [2.5, 13.1]);
const CURLED: Part = part("raccoon/curled", [82.4, 48.3], [41.2, 47.3], [41.2, 24.2]);
const HEAD: Part = part("", [52.3, 53.], [23.5, 45.5], [26.1, 26.5]);
const FACE: Part = part("", [57., 55.1], [28.5, 47.4], [28.5, 27.6]);

/// One painting of him without head, tail and arms. The joints are measured from the ground below him.
struct Body {
    picture: &'static str,
    size: Size,
    ground: Point,
    neck: Vec2,
    /// Where the arm in front hangs, and the one behind. On all fours they belong to the painting.
    shoulders: [Vec2; 2],
    tail: Vec2,
    /// How far the tail is up and the head bent forward, in degrees.
    tail_up: f64,
    bow: f64,
}

impl Body {
    const fn bowed(self, bow: f64) -> Body {
        Body { bow, ..self }
    }
}

type Pair = (f64, f64);

const fn body(picture: &'static str, size: [f64; 2], ground: Pair, neck: Pair, shoulders: [Pair; 2], tail: Pair, up: f64) -> Body {
    const fn at(p: Pair) -> Vec2 {
        Vec2::new(p.0, p.1)
    }
    Body {
        picture,
        size: Size::new(size[0], size[1]),
        ground: Point::new(ground.0, ground.1),
        neck: at(neck),
        shoulders: [at(shoulders[0]), at(shoulders[1])],
        tail: at(tail),
        tail_up: up,
        bow: 0.,
    }
}

const fn on_paws(picture: &'static str, size: [f64; 2], ground: Pair, neck: Pair, tail: Pair, up: f64) -> Body {
    body(picture, size, ground, neck, [(0., 0.); 2], tail, up)
}

const STAND: Body = body("raccoon/stand", [47.3, 77.7], (26.2, 76.9), (-0.9, -72.8), [(-5.2, -60.1), (5.2, -60.1)], (-20.7, -23.7), 52.);
const CROUCH: Body =
    body("raccoon/crouch", [51.8, 72.7], (28.7, 71.8), (3.4, -66.1), [(-2.2, -54.), (8.2, -52.9)], (-25.7, -17.9), 55.).bowed(2.);
const STOOP: Body =
    body("raccoon/stoop", [63.4, 79.4], (27.3, 78.4), (23.9, -66.6), [(11.9, -60.7), (19.3, -53.3)], (-21.6, -24.7), 74.).bowed(16.);
const DANGLE: Body = body("raccoon/dangle", [45.6, 92.9], (30.3, 79.), (-0.9, -72.8), [(-5.2, -60.1), (5.2, -60.1)], (-20.7, -23.7), 52.);
const SIT: Body = on_paws("raccoon/sit", [73.3, 68.], (33.9, 67.3), (31.8, -43.5), (-28.8, -10.), 16.);
const EDGE: Body = body("raccoon/edge-1", [52.6, 83.2], (20.8, 58.3), (4.3, -54.4), [(0., -41.8), (10.5, -41.8)], (-15.4, -9.7), 16.);
const ON_ALL_FOURS: Body = on_paws("raccoon/fours", [78.7, 65.4], (37.8, 63.5), (38.8, -38.5), (-33.2, -48.3), 10.);

/// On one leg, with the other foot at the ball.
const KICK: Body = body("raccoon/edge-2", [70.7, 81.6], (28., 81.), (-2.2, -77.2), [(-6.5, -64.6), (4., -64.6)], (-21.9, -32.5), 52.);

/// Sitting on an edge he kicks with one leg.
const KICKS: [Body; 4] = [
    EDGE,
    body("raccoon/edge-2", [70.7, 81.6], (21.5, 58.2), (4.3, -54.4), [(0., -41.8), (10.5, -41.8)], (-15.4, -9.7), 16.),
    EDGE,
    body("raccoon/edge-3", [69.3, 82.5], (22., 58.2), (4.3, -54.4), [(0., -41.8), (10.5, -41.8)], (-15.4, -9.7), 16.),
];

/// One cycle of steps on two legs.
const STEPS: [Body; 4] = [
    body("raccoon/step-far", [66.4, 79.6], (32.5, 78.9), (-0.9, -74.9), [(-5.2, -62.3), (5.2, -62.3)], (-20.7, -25.9), 52.),
    STAND,
    body("raccoon/step-near", [61.6, 79.4], (33.5, 78.6), (-0.9, -73.7), [(-5.2, -61.), (5.2, -61.)], (-20.7, -24.7), 52.),
    body("raccoon/pass-far", [47., 80.6], (26.7, 80.), (-0.9, -76.), [(-5.2, -63.4), (5.2, -63.4)], (-20.7, -27.), 52.),
];

/// The same with his weight against something.
const SHOVES: [Body; 3] = [
    body("raccoon/push-2", [69.2, 83.1], (30.4, 82.), (17.9, -74.8), [(9.1, -64.7), (18.9, -60.7)], (-19.6, -29.8), 63.).bowed(8.),
    body("raccoon/push-1", [64.5, 82.1], (32.9, 81.), (17.9, -73.7), [(9.1, -63.6), (18.9, -59.7)], (-22.4, -29.8), 63.).bowed(8.),
    body("raccoon/push-3", [53.7, 80.7], (21.6, 79.8), (17.9, -72.6), [(9.1, -62.5), (18.9, -58.6)], (-19.3, -28.7), 63.).bowed(8.),
];

const PACES: [Body; 6] = [
    on_paws("raccoon/fours-1", [91.9, 64.5], (48.7, 63.4), (38.8, -38.5), (-33.2, -48.3), 10.),
    ON_ALL_FOURS,
    on_paws("raccoon/fours-3", [81.7, 65.3], (40.3, 63.7), (38.8, -38.5), (-33.2, -48.3), 10.),
    on_paws("raccoon/fours-4", [96.7, 65.3], (47.1, 64.2), (38.8, -39.), (-33.2, -48.8), 10.),
    on_paws("raccoon/fours-5", [98.4, 65.1], (51., 63.7), (38.8, -38.5), (-33.2, -48.3), 10.),
    on_paws("raccoon/fours-6", [78.3, 63.7], (37.3, 62.5), (38.8, -37.3), (-33.2, -47.1), 10.),
];

const fn seen(picture: &'static str, size: [f64; 2], ground: [f64; 2]) -> Part {
    part(picture, size, ground, ground)
}

const FRONT_STAND: Part = seen("raccoon/front-stand", [65.7, 71.5], [32.9, 70.9]);
const FRONT_STEP: Part = seen("raccoon/front-step", [67.2, 70.8], [33.6, 70.3]);
const FRONT_WAVE: [Part; 2] =
    [seen("raccoon/front-wave1", [77.7, 85.9], [33., 85.3]), seen("raccoon/front-wave2", [74.7, 88.], [33., 87.4])];
const FRONT_GLASS: Part = seen("raccoon/front-glass", [77.7, 75.4], [38.8, 74.6]);
/// Without the arm he paints with.
const FRONT_REACH: Part = seen("raccoon/front-reach", [57., 77.7], [33., 77.]);
const BACK_STAND: Part = seen("raccoon/back-stand", [66., 75.8], [33., 75.1]);
const BACK_STEP: Part = seen("raccoon/back-step", [68.2, 76.5], [34.8, 75.6]);
/// Where that arm hangs, from the ground below him.
const FRONT_SHOULDER: Vec2 = Vec2::new(15.7, -62.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stance {
    Fours,
    Upright,
    Toward,
    Away,
    /// With both hands on the glass of the screen.
    Glass,
    /// With one finger on it, wherever his hand in front is.
    Painting,
    Waving,
    Curled,
}

/// What his back does while he stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bend {
    Straight,
    /// Down to the ground.
    Stooped,
    /// With his weight against something.
    Braced,
    Kicking,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grip {
    Open,
    Fist,
    /// One finger stretched out.
    Point,
    /// The palm flat against something.
    Push,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Hand {
    /// Where the palm is, from the corner of his frame.
    pub at: Point,
    pub grip: Grip,
}

const fn hand(grip: Grip, x: f64, y: f64) -> Hand {
    Hand { at: Point::new(x, y), grip }
}

pub(crate) const fn open(x: f64, y: f64) -> Hand {
    hand(Grip::Open, x, y)
}

pub(crate) const fn fist(x: f64, y: f64) -> Hand {
    hand(Grip::Fist, x, y)
}

pub(crate) const fn finger(x: f64, y: f64) -> Hand {
    hand(Grip::Point, x, y)
}

pub(crate) const fn push(x: f64, y: f64) -> Hand {
    hand(Grip::Push, x, y)
}

/// Something with a handle, held near its lower end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tool {
    pub name: &'static str,
    /// Which way it points from his hand, in radians.
    pub turn: f64,
    pub long: f64,
}

impl Tool {
    /// How much of it is ahead of his hand.
    pub const AHEAD: f64 = 0.84;

    fn draw(&self, at: Point, c: &mut dyn Canvas) {
        let size = size_of(self.name);
        let size = size * (self.long / size.height);
        c.begin(Group::Move(Affine::translate(at.to_vec2()) * Affine::rotate(self.turn + FRAC_PI_2)));
        paint(self.name, Rect::from_origin_size((-size.width / 2., -size.height * Self::AHEAD), size), c);
        c.end();
    }
}

/// How he holds himself at one moment. Angles are in degrees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pose {
    pub stance: Stance,
    pub face: &'static str,
    pub bend: Bend,
    /// How far into the bend he is, from 0 to 1.
    pub bent: f64,
    pub lean: f64,
    pub nod: f64,
    /// The hand in front of him and the one behind.
    pub hands: [Hand; 2],
    /// What each of them holds.
    pub tools: [Option<Tool>; 2],
    /// How many cycles of steps he has walked, unless he stands.
    pub steps: Option<f64>,
    pub tail: f64,
    /// Legs without ground below them, over an edge when he sits.
    pub dangling: bool,
    /// From 0 on all fours to 1 upright.
    pub rise: f64,
}

const fn still(face: &'static str) -> Pose {
    Pose {
        stance: Stance::Upright,
        face,
        bend: Bend::Straight,
        bent: 0.,
        lean: 0.,
        nod: 0.,
        hands: [open(74., 90.), open(78., 87.)],
        tools: [None; 2],
        steps: None,
        tail: 0.,
        dangling: false,
        rise: 1.,
    }
}

impl Pose {
    pub fn new(stance: Stance, face: &'static str) -> Self {
        Self { stance, rise: if stance == Stance::Fours { 0. } else { 1. }, ..still(face) }
    }

    pub fn stooped(face: &'static str, hands: [Hand; 2]) -> Self {
        Self { bend: Bend::Stooped, bent: 1., hands, ..still(face) }
    }

    pub fn braced(face: &'static str, hands: [Hand; 2]) -> Self {
        Self { bend: Bend::Braced, bent: 1., hands, ..still(face) }
    }

    pub fn kicking(face: &'static str, hands: [Hand; 2]) -> Self {
        Self { bend: Bend::Kicking, bent: 1., hands, lean: -9., ..still(face) }
    }

    fn sideways(&self) -> bool {
        matches!(self.stance, Stance::Fours | Stance::Upright)
    }

    /// Whether his hands are free.
    fn stands(&self) -> bool {
        self.sideways() && (self.rise > 0.6 || (self.dangling && self.rise > 0.25))
    }

    /// The painting for this moment, and how far it leans over the ground.
    fn body(&self) -> (&'static Body, f64) {
        let frame = |steps: f64, count: usize| (steps.rem_euclid(1.) * count as f64) as usize % count;
        let lean = self.lean.to_radians().tan();
        let body = match (self.steps, self.rise) {
            (Some(steps), rise) if rise <= 0.25 => &PACES[frame(steps, PACES.len())],
            (_, rise) if rise <= 0.25 => &ON_ALL_FOURS,
            (steps, rise) if rise <= 0.6 && self.dangling => &KICKS[frame(steps.unwrap_or(0.), KICKS.len())],
            (_, rise) if rise <= 0.6 => &SIT,
            (_, rise) if rise < 1. => &CROUCH,
            _ if self.dangling => &DANGLE,
            (steps, _) => {
                // Straight until he is halfway down, then the bent one, so the change does not show.
                let over = |far: f64| lean + far * if self.bent < 0.5 { self.bent } else { self.bent - 1. };
                return match self.bend {
                    Bend::Stooped if self.bent < 0.5 => (&STAND, over(0.34)),
                    Bend::Stooped => (&STOOP, over(0.34)),
                    Bend::Kicking if self.bent >= 0.5 => (&KICK, lean),
                    Bend::Braced if self.bent >= 0.5 => (&SHOVES[steps.map_or(1, |steps| frame(steps, SHOVES.len()))], over(0.25)),
                    _ => (steps.map_or(&STAND, |steps| &STEPS[frame(steps, STEPS.len())]), over(0.25)),
                };
            }
        };
        (body, lean)
    }
}

/// How he sits for a picture.
pub(crate) fn sitting(name: &str) -> Pose {
    let upright = |face, hands| Pose { hands, ..Pose::new(Stance::Upright, face) };
    match name {
        "wash" => Pose::stooped("sniff", [open(REACH_LOW.x, REACH_LOW.y), open(REACH_LOW.x + 6., REACH_LOW.y - 3.)]),
        "caught" => Pose::new(Stance::Glass, "wow"),
        "loot" => upright("grin", [fist(86., 58.), fist(91., 56.)]),
        "wave" => Pose::new(Stance::Waving, "grin"),
        "angry" => upright("angry", [fist(82., 82.), fist(88., 78.)]),
        "sleep" => Pose::new(Stance::Curled, "sleep"),
        _ => Pose::new(Stance::Upright, "calm"),
    }
}

/// Something is in his hands, right under his nose.
pub(crate) const INSPECTING: Pose = Pose { hands: [fist(84., 68.), fist(88., 64.)], nod: 6., ..still("sniff") };
/// The loot goes between his teeth, the way one tests a coin.
pub(crate) fn biting(face: &'static str) -> Pose {
    Pose { hands: [fist(82., 52.), fist(86., 50.)], lean: 3., ..still(face) }
}

/// What he has at hand outside of a prank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gear {
    Letter,
    Magnifier,
    Nuts,
    Typewriter,
}

/// How long he bows with a letter.
const BOW_MS: f64 = 1700.;
/// When he takes up the nuts, in every round of what his hands do, and for how long.
const NUTS_AT: f64 = 2400.;
const NUTS_MS: f64 = 3000.;
const ROUND_MS: f64 = 16_000.;

/// Something is behind his back, and he knows of nothing.
pub(crate) const INNOCENT: Pose = Pose { hands: [fist(28., 94.), fist(34., 92.)], lean: -4., nod: -12., ..still("calm") };

/// How he is right now, on his way to how he wants to be.
pub(crate) struct Puppet(Pose);

impl Default for Puppet {
    fn default() -> Self {
        Self(Pose::new(Stance::Upright, "calm"))
    }
}

impl Puppet {
    fn settle(&mut self, goal: Pose, dt: f64) {
        let was = self.0;
        // A beat waits for nobody, and a line shows how far behind the hand is.
        let at_once = goal.tools[0].is_some() || goal.stance == Stance::Painting;
        let k = 1. - (-dt / if at_once { 20. } else { 60. }).exp();
        let near = |a: f64, b: f64| mix(a, b, k);
        let toward = |a: f64, b: f64, ms: f64| a + (b - a).clamp(-dt / ms, dt / ms);
        let hand = |i: usize| Hand { at: was.hands[i].at.lerp(goal.hands[i].at, k), grip: goal.hands[i].grip };
        // He straightens up from one bend before he goes into another.
        let (bend, bent) = if goal.bend == was.bend || was.bent == 0. {
            (goal.bend, toward(was.bent, goal.bent, 140.))
        } else {
            (was.bend, toward(was.bent, 0., 140.))
        };
        self.0 = Pose {
            bend,
            bent,
            lean: near(was.lean, goal.lean),
            nod: near(was.nod, goal.nod),
            tail: near(was.tail, goal.tail),
            hands: [hand(0), hand(1)],
            rise: toward(was.rise, goal.rise, 260.),
            ..goal
        };
    }

    /// Where he holds things, or his nose while he has no hand free.
    pub fn grip(&self) -> Point {
        if self.0.stands() { Sideways::of(&self.0).near_arm(&self.0).1.tip } else { Point::new(114., 90.) }
    }
}

fn head(view: &str, face: &str, part: Part, at: Point, turn: f64, hat: &mut dyn FnMut(&mut dyn Canvas), c: &mut dyn Canvas) {
    c.begin(Group::Move(part.place(at, turn)));
    let picture = Picture::Ours(format!("raccoon/{view}-{face}").into());
    c.picture(&picture, WHOLE, Rect::from_origin_size(Point::ZERO, part.size), Tint::None);
    hat(c);
    c.end();
}

/// The names of all pictures of him and his hats, for whoever has to fetch them before they can be drawn.
pub fn raccoon_pictures() -> impl Iterator<Item = Cow<'static, str>> {
    PARTS.into_iter().map(Cow::from).chain(hats::of_raccoon().map(Cow::from))
}

/// Draws him looking to the right. `hat` draws on the picture of his head, or on all of him while he is
/// rolled up.
pub(crate) fn draw(pose: &Pose, hat: &mut dyn FnMut(&mut dyn Canvas), c: &mut dyn Canvas) {
    match pose.stance {
        Stance::Curled => {
            CURLED.draw(FEET, 0., Tint::None, c);
            c.begin(Group::Move(CURLED.place(FEET, 0.)));
            hat(c);
            c.end();
        }
        Stance::Fours | Stance::Upright => sideways(pose, hat, c),
        _ => front(pose, hat, c),
    }
}

/// His arm in front once more, over whatever he holds.
pub(crate) fn draw_near_arm(pose: &Pose, c: &mut dyn Canvas) {
    if pose.stands() {
        Sideways::of(pose).draw_near_arm(pose, c);
    }
}

/// Draws into his frame, mirrored if he looks to the left.
pub(crate) fn facing(dir: f64, c: &mut dyn Canvas, draw: impl FnOnce(&mut dyn Canvas)) {
    if dir > 0. { draw(c) } else { mirrored(FEET.x, c, draw) }
}

fn mirrored(x: f64, c: &mut dyn Canvas, draw: impl FnOnce(&mut dyn Canvas)) {
    c.begin(Group::Move(Affine::translate((2. * x, 0.)) * Affine::FLIP_X));
    draw(c);
    c.end();
}

fn arm(root: Point, hand: Hand) -> (Limb, Bent) {
    let lower = match hand.grip {
        Grip::Open => ARM_OPEN,
        Grip::Fist => ARM_FIST,
        Grip::Point => ARM_POINT,
        Grip::Push => ARM_PUSH,
    };
    let limb = Limb { upper: ARM_UPPER, lower, way: 1. };
    (limb, limb.reach(root, hand.at))
}

/// His body from the side, leaning over his feet.
struct Sideways {
    body: &'static Body,
    place: Affine,
}

impl Sideways {
    fn of(pose: &Pose) -> Self {
        let (body, lean) = pose.body();
        Self { body, place: Affine::translate(FEET.to_vec2()) * Affine::skew(-lean, 0.) }
    }

    fn at(&self, joint: Vec2) -> Point {
        self.place * joint.to_point()
    }

    fn near_arm(&self, pose: &Pose) -> (Limb, Bent) {
        arm(self.at(self.body.shoulders[0]), pose.hands[0])
    }

    fn draw_near_arm(&self, pose: &Pose, c: &mut dyn Canvas) {
        let (limb, bent) = self.near_arm(pose);
        if let Some(tool) = pose.tools[0] {
            tool.draw(bent.tip, c);
        }
        limb.draw(self.at(self.body.shoulders[0]), &bent, Tint::None, c);
    }
}

fn sideways(pose: &Pose, hat: &mut dyn FnMut(&mut dyn Canvas), c: &mut dyn Canvas) {
    let him = Sideways::of(pose);
    let body = him.body;
    TAIL.draw(him.at(body.tail), (body.tail_up + pose.tail).to_radians(), Tint::None, c);
    if pose.stands() {
        let shoulder = him.at(body.shoulders[1]);
        let (limb, bent) = arm(shoulder, pose.hands[1]);
        if let Some(tool) = pose.tools[1] {
            tool.draw(bent.tip, c);
        }
        limb.draw(shoulder, &bent, Tint::Shaded, c);
    }
    c.begin(Group::Move(him.place * Affine::translate(-body.ground.to_vec2())));
    c.picture(&Picture::of(body.picture), WHOLE, Rect::from_origin_size(Point::ZERO, body.size), Tint::None);
    c.end();
    head("heads", pose.face, HEAD, him.at(body.neck), (body.bow + pose.nod).to_radians(), hat, c);
    if pose.stands() {
        him.draw_near_arm(pose, c);
    }
}

/// How he leans from the front, with his feet where they are.
fn leaning(pose: &Pose) -> Affine {
    Affine::translate(FEET.to_vec2()) * Affine::skew(-pose.lean.to_radians().tan(), 0.) * Affine::translate(-FEET.to_vec2())
}

/// The arm he paints with, and where it hangs.
fn painting_arm(pose: &Pose) -> (Point, Limb, Bent) {
    let shoulder = leaning(pose) * (FEET + FRONT_SHOULDER);
    let (limb, bent) = arm(shoulder, pose.hands[0]);
    (shoulder, limb, bent)
}

fn front(pose: &Pose, hat: &mut dyn FnMut(&mut dyn Canvas), c: &mut dyn Canvas) {
    const NECK: Vec2 = Vec2::new(0., -68.5);
    let away = pose.stance == Stance::Away;
    let (stand, step) = if away { (BACK_STAND, BACK_STEP) } else { (FRONT_STAND, FRONT_STEP) };
    // Every other picture of a walk is a step, first with one foot, then with the other.
    let quarter = pose.steps.map_or(1, |steps| (steps.rem_euclid(1.) * 4.) as u32);
    let (body, other_foot) = match pose.stance {
        Stance::Glass => (FRONT_GLASS, false),
        Stance::Painting => (FRONT_REACH, false),
        Stance::Waving => (FRONT_WAVE[usize::from(pose.nod > 0.)], false),
        _ if quarter.is_multiple_of(2) => (step, quarter == 2),
        _ => (stand, false),
    };
    let up = if pose.steps.is_some() && quarter % 2 == 1 { 1. } else { 0. };
    let paint = |c: &mut dyn Canvas| {
        let body = |c: &mut dyn Canvas| body.draw(FEET, 0., Tint::None, c);
        if other_foot { mirrored(FEET.x, c, body) } else { body(c) }
    };
    let tail = |x: f64, turn: f64, c: &mut dyn Canvas| {
        let root = FEET + Vec2::new(x, -22. - up);
        mirrored(FEET.x, c, |c| TAIL.draw(root, (turn + pose.tail).to_radians(), Tint::None, c));
    };
    c.begin(Group::Move(leaning(pose)));
    if away {
        paint(c);
        tail(0., 24., c);
    } else {
        tail(-7., 30., c);
        paint(c);
    }
    let face = match pose.face {
        _ if away => "back",
        "sleep" => "blink",
        "sniff" => "calm",
        face => face,
    };
    head("faces", face, FACE, FEET + NECK - Vec2::new(0., up), pose.nod.to_radians(), hat, c);
    c.end();
    if pose.stance == Stance::Painting {
        let (shoulder, limb, bent) = painting_arm(pose);
        limb.draw(shoulder, &bent, Tint::None, c);
    }
}

impl World {
    fn walks(&self) -> bool {
        self.g.act == Act::Walk || self.g.approaching.is_some()
    }

    /// Whatever he does with his hands he does standing. On all fours he only gets about.
    fn raccoon_pose(&self) -> Pose {
        let g = &self.g;
        let (now, age) = (self.now, self.now - g.since);
        let errand = self.errand.as_ref();
        let calm = if self.rampage() {
            "angry"
        } else if now % 3900. < 140. {
            "blink"
        } else {
            "calm"
        };
        let standing = Pose::new(Stance::Upright, calm);
        if g.front {
            return Pose::new(Stance::Glass, if now < g.leaning_in { "squash" } else { calm });
        }
        let walks = self.walks();
        let long = if self.rampage() { 2. } else { 1. };
        let steps = |length: f64| walks.then_some(g.walked / length / long);
        let swing = |ms: f64| wave(now / ms);
        match g.act {
            Act::Carried => {
                let far = 4. * swing(300.);
                let hands = [open(78. + far, 106.), open(84. - far, 104.)];
                return Pose { hands, dangling: true, tail: 14. * swing(420.), ..Pose::new(Stance::Upright, "wow") };
            }
            Act::Snap if age < SNAP_MS => return Pose { hands: [open(90., 66.), open(94., 60.)], lean: 8., face: "wow", ..standing },
            Act::Snap => return Pose { hands: [fist(REACH.x, REACH.y), fist(REACH.x + 4., REACH.y - 3.)], face: "grin", ..standing },
            Act::Reach => {
                let hands = [fist(REACH_LOW.x, REACH_LOW.y), fist(REACH_LOW.x + 5., REACH_LOW.y - 2.)];
                return Pose::stooped("sniff", hands);
            }
            _ => {}
        }
        match self.gear() {
            Some(Gear::Letter) => return Pose::stooped("grin", [open(94., 100.), open(98., 97.)]),
            Some(Gear::Typewriter) => {
                let tap =
                    |ms: f64, side: f64| open(87. + 4. * wave(now / ms + side), if beat(now + side * 130., 130.) { 116. } else { 110. });
                return Pose { nod: 3. * swing(900.), ..Pose::stooped(calm, [tap(1700., 0.), tap(1300., 1.)]) };
            }
            Some(Gear::Magnifier) => {
                let along = 3. * swing(2400.);
                return Pose { hands: [fist(86. + along, 80.), open(80., 92.)], lean: 7., nod: 10. + along, face: "sniff", ..standing };
            }
            _ => {}
        }
        if let Some(e) = errand {
            if let Some(peek) = e.peek {
                let face = if g.act == Act::Honk { "shout" } else { "grin" };
                let hands = if peek == Peek::Below { [fist(80., 62.), fist(86., 60.)] } else { standing.hands };
                return Pose { hands, face, ..standing };
            }
            if let Some(pose) = e.posture {
                let length = match pose {
                    Pose { bend: Bend::Braced, .. } => SHOVE,
                    Pose { stance: Stance::Fours, .. } => TROT,
                    _ => STEP,
                };
                return Pose { steps: steps(length).or(pose.steps), ..pose };
            }
            if e.chasing && walks && !self.rampage() {
                let reach = 3. * swing(360.);
                let hands = [open(88., 68. + reach), open(92., 62. - reach)];
                return Pose { hands, lean: 10., face: "grin", steps: steps(STEP), ..standing };
            }
            if e.shoving {
                let hands = [push(PUSH.x, PUSH.y), push(PUSH.x, PUSH.y - 10.)];
                return Pose { steps: steps(SHOVE), ..Pose::braced("angry", hands) };
            }
            if e.pointer {
                return Pose { hands: [fist(86., 60.), fist(91., 57.)], face: "grin", steps: steps(STEP), ..standing };
            }
            if e.held.is_some() {
                let hands = [fist(84., 78.), fist(89., 75.)];
                return Pose { hands, lean: if e.backwards { -8. } else { 0. }, face: "grin", steps: steps(STEP), ..standing };
            }
            if e.waiting && !walks {
                let hand = open(84. + 4. * swing(520.), 48.);
                return Pose { hands: [hand, standing.hands[1]], face: "grin", ..standing };
            }
        }
        match self.facing() {
            Some(Facing::Toward) => return Pose { steps: steps(STEP), ..Pose::new(Stance::Toward, calm) },
            Some(Facing::Away) => return Pose { steps: steps(STEP), ..Pose::new(Stance::Away, calm) },
            None => {}
        }
        match g.act {
            Act::Walk => Pose { steps: steps(TROT), tail: 5. * swing(700.), ..Pose::new(Stance::Fours, calm) },
            Act::Sleep => Pose::new(Stance::Curled, "sleep"),
            Act::Shake => Pose { lean: 4. * swing(140.), nod: -6. * swing(140.), ..Pose::new(Stance::Fours, "angry") },
            Act::Honk => Pose { hands: [open(86., 62.), open(91., 59.)], nod: -8., face: "shout", ..standing },
            Act::Ask => Pose { hands: [open(84. + 4. * swing(520.), 48.), standing.hands[1]], face: "grin", ..standing },
            Act::Giggle => Pose { hands: [open(80., 68.), open(84., 66.)], nod: 4. * swing(160.), face: "grin", ..standing },
            Act::Peck => {
                let rub = 5. * swing(260.);
                let hands = [open(REACH_LOW.x + rub, REACH_LOW.y), open(REACH_LOW.x + 4. - rub, REACH_LOW.y - 3.)];
                Pose::stooped("sniff", hands)
            }
            _ => Pose { tail: 4. * swing(2600.), ..self.fiddle(standing) },
        }
    }

    fn gear(&self) -> Option<Gear> {
        let g = &self.g;
        if g.front || self.errand.is_some() || g.approaching.is_some() || self.facing().is_some() {
            return None;
        }
        match g.act {
            Act::Honk if self.has_letter() && self.now - g.since < BOW_MS => Some(Gear::Letter),
            Act::Idle if self.works() => Some(if self.now % 20_000. < 13_000. { Gear::Typewriter } else { Gear::Magnifier }),
            Act::Idle if !self.open && g.puppet.0.bent == 0. && (NUTS_AT..NUTS_AT + NUTS_MS).contains(&(self.now % ROUND_MS)) => {
                Some(Gear::Nuts)
            }
            _ => None,
        }
    }

    fn draw_gear(&self, gear: Gear, c: &mut dyn Canvas) {
        let [near, far] = self.g.puppet.0.hands.map(|hand| hand.at);
        match gear {
            Gear::Typewriter => paint("typewriter", Rect::from_origin_size((75., FEET.y - 59.), size_of("typewriter")), c),
            Gear::Magnifier => {
                // Its handle points at him.
                let size = size_of("magnifier");
                c.begin(Group::Move(Affine::translate((near.x - 5. + size.width, near.y - 38.)) * Affine::FLIP_X));
                paint("magnifier", size.to_rect(), c);
                c.end();
            }
            Gear::Letter => {
                let paper = Rect::from_center_size((0., 0.), (38., 26.));
                c.begin(Group::Move(Affine::translate(near.midpoint(far).to_vec2() + Vec2::new(6., -7.)) * Affine::rotate(-0.12)));
                c.shadow(paper, 2., 5., SHADE);
                c.fill(&paper.to_path(0.1), &rgb(0xfdf6e3).into());
                let mut flap = BezPath::new();
                flap.move_to((-19., -13.));
                flap.line_to((0., 3.));
                flap.line_to((19., -13.));
                c.stroke(&flap, &rgb(0xc9b88f).into(), &Stroke::new(1.4));
                c.fill(&Circle::new((0., 2.), 4.).to_path(0.1), &rgb(0xb23a30).into());
                c.end();
            }
            Gear::Nuts => {
                const TURN: f64 = 990.;
                for i in 0..3 {
                    // High from one hand to the other, and straight back.
                    let k = ((self.now % ROUND_MS - NUTS_AT) / TURN + f64::from(i) / 3.).rem_euclid(1.);
                    let at = if k < 0.8 {
                        let k = k / 0.8;
                        Point::new(mix(near.x, far.x, k), 78. - 76. * 4. * k * (1. - k))
                    } else {
                        Point::new(mix(far.x, near.x, (k - 0.8) / 0.2), 80.)
                    };
                    paint("nut", Rect::from_center_size(at, size_of("nut") * 0.6), c);
                }
            }
        }
    }

    // His hands are never quite still.
    fn fiddle(&self, standing: Pose) -> Pose {
        let swing = |ms: f64| wave(self.now / ms);
        let [near, far] = standing.hands.map(|hand| hand.at);
        match self.now % ROUND_MS {
            t if t < 1800. => {
                let rub = 2.5 * swing(300.);
                Pose { hands: [open(near.x, near.y + rub), open(far.x, far.y - rub)], ..standing }
            }
            t if self.gear() == Some(Gear::Nuts) => {
                let toss = |side: f64| 4. * wave((t - NUTS_AT) / 330. + side);
                Pose { hands: [open(82., 86. + toss(0.)), open(98., 84. + toss(0.5))], nod: -12., face: "grin", ..standing }
            }
            // He washes his face.
            t if (6000. ..8200.).contains(&t) => {
                let round = Vec2::from_angle(self.now / 70.) * 4.;
                let hands = [open(79. + round.x, 62. + round.y), open(83. - round.x, 60. - round.y)];
                Pose { hands, nod: 5. * swing(440.), face: "blink", ..standing }
            }
            // He counts something on his fingers.
            t if (11_000. ..13_400.).contains(&t) => {
                let digit = ((t - 11_000.) / 480.).floor();
                let tap = if (t - 11_000.) % 480. < 200. { 0. } else { 6. };
                Pose { hands: [open(84., 74.), finger(80. + 2. * digit, 64. - tap)], nod: 8., ..standing }
            }
            _ => standing,
        }
    }

    pub(crate) fn move_raccoon(&mut self, dt: f64) {
        let half = |pose: &Pose| pose.steps.map(|steps| (steps * 2.).floor());
        let was = half(&self.g.puppet.0);
        let mut goal = self.raccoon_pose();
        if self.mouth().is_some() && !beat(self.now, 130.) {
            goal.face = "shout";
        }
        self.g.puppet.settle(goal, dt);
        if self.walks() && was.is_some() && half(&goal).is_some_and(|step| Some(step) != was) {
            self.take_of("paw", 4, 0.35);
        }
    }

    // From his own frame to the screen, with everything that shakes or stretches him as a whole.
    fn raccoon_place(&self) -> Affine {
        let g = &self.g;
        let age = self.now - g.since;
        let (mut shift, mut turn, mut squash) = (Vec2::ZERO, g.tilt, Vec2::new(1., 1.));
        match g.act {
            Act::Carried => turn += 7. * wave(age / 600.),
            Act::Giggle => shift.y = -3. * ease_in_out(to_and_fro(age, 160.)),
            Act::Sleep => {
                let k = ease_in_out(to_and_fro(age, 1500.));
                squash = Vec2::new(mix(1., 1.02, k), mix(1., 0.96, k));
            }
            _ => {}
        }
        if self.now < g.leaning_in {
            squash = Vec2::new(1.12, 1.12);
        }
        let shiver = share(self.now - g.shivered, 800.);
        if shiver < 1. {
            turn += if beat(self.now, 60.) { 1.5 } else { -1.5 };
        }
        let up = if g.hanging { -1. } else { g.size };
        Affine::translate(shift + FEET.to_vec2())
            * Affine::rotate(turn.to_radians())
            * Affine::scale_non_uniform(g.dir * g.size * squash.x * g.swell.x, up * squash.y * g.swell.y)
            * Affine::translate(-FEET.to_vec2())
    }

    pub(crate) fn draw_raccoon(&self, c: &mut dyn Canvas) {
        let pose = &self.g.puppet.0;
        c.begin(Group::Move(self.raccoon_place()));
        draw(pose, &mut |c| hats::on_raccoon(self, pose, c), c);
        // He takes nothing up before he is on his feet.
        if let Some(gear) = self.gear().filter(|_| pose.rise > 0.95) {
            self.draw_gear(gear, c);
            draw_near_arm(pose, c);
        }
        c.end();
    }

    /// Where the finger is that he paints with.
    pub(crate) fn fingertip(&self) -> Point {
        self.spot(painting_arm(&self.g.puppet.0).2.tip)
    }

    /// The arm in front of him once more, over whatever he holds.
    pub(crate) fn draw_near_arm(&self, c: &mut dyn Canvas) {
        c.begin(Group::Move(Affine::translate(self.g.at.to_vec2()) * self.raccoon_place()));
        draw_near_arm(&self.g.puppet.0, c);
        c.end();
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use peniko::{Brush, Color};
    use serde_json::json;

    use super::*;
    use crate::canvas::{Block, Ink};
    use crate::goose::tests::{click, clips, goose, letter, middle, until};
    use crate::shell::{PanelAct, WindowInFront};
    use crate::stage::Kind;
    use crate::{Effect, Goose, Input};

    #[derive(Default)]
    struct Names(Vec<String>);

    impl Canvas for Names {
        fn begin(&mut self, _: Group) {}
        fn end(&mut self) {}
        fn fill(&mut self, _: &BezPath, _: &Brush) {}
        fn stroke(&mut self, _: &BezPath, _: &Brush, _: &Stroke) {}
        fn shadow(&mut self, _: Rect, _: f64, _: f64, _: Color) {}
        fn picture(&mut self, picture: &Picture, _: Rect, _: Rect, _: Tint) {
            if let Picture::Ours(name) = picture {
                self.0.push(name.to_string());
            }
        }
        fn text(&mut self, _: &Block, _: Point, _: &Ink) {}
    }

    fn told(prank: &str) -> Goose {
        let mut raccoon = goose(json!({ "helper": "raccoon" }));
        raccoon.input(Input::Poke(format!("prank:{prank}")));
        raccoon
    }

    fn upright(raccoon: &Goose) -> bool {
        raccoon.play.with(|w| w.g.puppet.0.stands())
    }

    #[test]
    fn his_hands_close_where_he_aims() {
        for (act, goal) in [(Act::Snap, REACH), (Act::Reach, REACH_LOW)] {
            for dir in [1., -1.] {
                let raccoon = goose(json!({ "helper": "raccoon" }));
                raccoon.play.with(|w| {
                    w.g.dir = dir;
                    w.act(act, None);
                    w.now += 2000.;
                    w.move_raccoon(2000.);
                    let goal = Point::new(w.g.at.x + w.ahead(goal, dir), w.g.at.y + goal.y);
                    assert!(w.beak().distance(goal) < 0.5, "{act:?} {dir}: {:?} {goal:?}", w.beak());
                });
            }
        }
    }

    #[test]
    fn he_runs_on_all_fours_and_carries_on_two_legs() {
        let mut raccoon = told("fetch");
        let walks = |w: &World| w.g.act == Act::Walk;
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| walks(w)) && !upright(r)));
        assert!(until(&mut raccoon, |r, _| {
            r.play.with(|w| walks(w) && w.errand.as_ref().is_some_and(|e| e.held.is_some())) && upright(r)
        }));
    }

    #[test]
    fn he_types_while_he_works_and_reads_in_between() {
        let mut raccoon = goose(json!({ "helper": "raccoon", "mode": "quiet", "brains": [{ "id": 1 }] }));
        raccoon.play.with(|w| w.tasks.demo = false);
        let at = middle(&raccoon);
        click(&mut raccoon, at);
        until(&mut raccoon, |r, _| r.play.with(|w| w.g.act == Act::Idle));
        assert_eq!(raccoon.play.with(|w| w.gear()), None);
        raccoon.input(Input::Panel(PanelAct::Send { text: "Hello".into(), pictures: vec![], files: vec![] }));
        for gear in [Gear::Typewriter, Gear::Magnifier] {
            assert!(until(&mut raccoon, |r, _| r.play.with(|w| w.gear()) == Some(gear)), "{gear:?}");
        }
    }

    #[test]
    fn he_juggles_when_there_is_nothing_to_do() {
        let mut raccoon = goose(json!({ "helper": "raccoon", "mode": "quiet" }));
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| w.gear()) == Some(Gear::Nuts)));
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| w.gear()).is_none()));
    }

    #[test]
    fn he_hands_over_a_letter_with_a_bow() {
        let mut raccoon =
            goose(json!({ "helper": "raccoon", "mode": "quiet", "doneSound": "drop", "feeds": [{ "id": 4, "client": "feed" }] }));
        letter(&mut raccoon);
        raccoon.play.with(|w| {
            assert_eq!(w.gear(), Some(Gear::Letter));
            assert_eq!(w.raccoon_pose().bend, Bend::Stooped);
        });
    }

    #[test]
    fn he_hides_the_pointer_behind_his_back_before_he_gives_it_up() {
        let mut raccoon = told("mouse");
        let behind = |w: &World| w.errand.as_ref().is_some_and(|e| e.pointer) && w.g.dir * (w.beak().x - w.middle()) < -10.;
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| behind(w))));
        assert!(until(&mut raccoon, |r, _| r.play.with(|w| w.errand.is_none() && w.stage.count(Kind::Pointer) == 0)));
    }

    #[test]
    fn his_mouth_moves_as_long_as_he_chitters() {
        let raccoon = goose(json!({ "helper": "raccoon" }));
        raccoon.play.with(|w| {
            let start = w.now;
            w.sound("chitter-1");
            let mut faces = |from: f64| {
                let all = (0..20).map(|i| {
                    w.now = start + from + f64::from(i) * 40.;
                    w.move_raccoon(40.);
                    w.g.puppet.0.face
                });
                all.filter(|face| *face == "shout").count()
            };
            assert!((5..=15).contains(&faces(0.)));
            assert_eq!(faces(1000.), 0);
        });
    }

    #[test]
    fn he_wears_his_own_hat_however_he_holds_himself() {
        let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src");
        for hat in ["crown", "party", "pickelhaube", "pumpkin", "santa", "tophat"] {
            let raccoon = goose(json!({ "helper": "raccoon", "hats": { "raccoon": hat } }));
            for (stance, view) in [
                (Stance::Fours, "side"),
                (Stance::Upright, "side"),
                (Stance::Toward, "front"),
                (Stance::Glass, "front"),
                (Stance::Away, "back"),
                (Stance::Curled, "curled"),
            ] {
                let mut names = Names::default();
                raccoon.play.with(|w| {
                    w.g.puppet.0 = Pose::new(stance, "calm");
                    w.draw_raccoon(&mut names);
                });
                let worn: Vec<_> = names.0.iter().filter(|name| name.starts_with("props/hats/")).collect();
                assert_eq!(worn, [&format!("props/hats/raccoon-{view}-{hat}")], "{stance:?}");
                assert!(pictures.join(format!("{}.webp", worn[0])).exists(), "{worn:?}");
                assert!(raccoon_pictures().any(|name| name == *worn[0]), "{worn:?}");
            }
        }
    }

    #[test]
    fn every_part_of_him_has_a_picture() {
        let mut names = Names::default();
        let all =
            [Stance::Fours, Stance::Upright, Stance::Toward, Stance::Away, Stance::Glass, Stance::Painting, Stance::Waving, Stance::Curled];
        let hands = [[open(80., 80.), fist(80., 80.)], [finger(80., 80.), finger(80., 80.)], [push(80., 80.), push(80., 80.)]];
        for stance in all {
            for face in ["calm", "blink", "grin", "shout", "wow", "angry", "sniff", "sleep"] {
                draw(&Pose::new(stance, face), &mut |_| {}, &mut names);
            }
        }
        for step in 0..12 {
            for (pose, nod) in [(Pose::stooped("calm", hands[0]), 0.), (Pose::braced("calm", hands[2]), 0.), (still("calm"), 1.)] {
                for stance in [Stance::Upright, Stance::Toward, Stance::Away, Stance::Waving] {
                    let pose = Pose { stance, nod, hands: hands[step % 3], steps: Some(step as f64 / 12.), ..pose };
                    draw(&pose, &mut |_| {}, &mut names);
                    draw(&Pose { rise: step as f64 / 12., dangling: step % 2 > 0, ..pose }, &mut |_| {}, &mut names);
                }
            }
        }
        let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src");
        let missing: Vec<_> = PARTS.iter().filter(|name| !pictures.join(format!("{name}.webp")).exists()).collect();
        assert!(missing.is_empty(), "{missing:?}");
        let unknown: Vec<_> = names.0.iter().filter(|name| !PARTS.contains(&name.as_str())).collect();
        assert!(unknown.is_empty(), "{unknown:?}");
    }

    #[test]
    fn his_legs_swing_without_a_sound_while_he_rides_on_a_window() {
        let mut raccoon = told("climb");
        let window = WindowInFront { id: 7, place: Rect::new(300., 220., 900., 600.) };
        let mut swings = vec![];
        while raccoon.play.with(|w| w.errand.is_some()) {
            let effects = raccoon.step(16.);
            if effects.contains(&Effect::AskFront) {
                raccoon.input(Input::Front(Some(window)));
            }
            let pose = raccoon.play.with(|w| w.g.puppet.0);
            if pose.dangling && pose.rise == 0.5 {
                swings.push(pose.steps);
                assert!(!clips(&effects).iter().any(|name| name.starts_with("paw")));
            }
        }
        assert!(swings.len() > 400 && swings.iter().all(Option::is_some));
        swings.dedup();
        assert!(swings.len() > 100, "{}", swings.len());
    }
}
