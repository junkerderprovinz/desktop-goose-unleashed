//! The longer pranks.

use std::cell::{Cell, RefCell};
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2, TAU};
use std::rc::Rc;

use kurbo::{Affine, BezPath, Ellipse, Point, Rect, Shape, Size, Vec2};
use peniko::{Color, Gradient};

use super::scraps;
use crate::art::{INK, WHITE, card, rgb, round};
use crate::bubble::{Bubble, Speaker};
use crate::canvas::{Align, Block, Canvas, Face, Font, Group, Ink, Picture, Tint};
use crate::figure::{Act, Pose, STRIDE, WHOLE, cell, draw_ghost, draw_sprite, frame_of, ghost_shade, pose};
use crate::mind::{held, scare};
use crate::motion::{along, beat, ease, ease_in, ease_in_out, ease_out, mix, part, to_and_fro};
use crate::raccoon::{self, Stance};
use crate::script::next_frame;
use crate::settings::Helper;
use crate::shell::Cue;
use crate::stage::{Cross, Depth, Id, Kind, Node};
use crate::world::{Play, World};

fn left_or_right(w: &mut World) -> f64 {
    if w.rng.bool() { 1. } else { -1. }
}

/// Walks her there and lets something keep up with her on every frame.
pub(super) async fn walk_along(play: &Play, to: Point, mut each: impl FnMut(&mut World)) {
    play.with(|w| {
        w.g.target = Some(to);
        w.g.arrived = false;
    });
    while !play.with(|w| {
        each(w);
        w.g.arrived
    }) {
        next_frame().await;
    }
}

const PLUMES: usize = 16;

pub(crate) fn feather(play: &Play) {
    play.perform(|play| async move {
        let _still = play.at_the_end(|play| {
            play.with(|w| {
                if w.g.act == Act::Shake {
                    w.act(Act::Idle, None);
                }
            });
        });
        play.with(|w| {
            w.act(Act::Shake, None);
            w.sound_at("wings", 0.6);
        });
        for _ in 0..PLUMES {
            play.with(plume);
            play.wait(70.).await;
        }
        play.wait(400.).await;
        play.act(Act::Idle, None);
        play.wait(1400.).await;
        play.say("feathers", 2200.);
    });
}

/// One feather, which sails to the ground from side to side and stays there for a while.
fn plume(w: &mut World) {
    let x = w.between(25., 115.);
    let at = Point::new(w.across(x), w.g.at.y + w.between(30., 95.));
    let width = w.between(14., 26.);
    let fall = w.g.at.y + w.height() - w.between(6., 24.) - at.y;
    let (drift, spin, ms) = (w.between(-70., 70.), w.between(-170., 170.), w.between(1800., 3200.));
    let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        let k = part(node.age(w.now), ms);
        let sway = |a, b, c| along(&[(0., 0.), (0.25, a), (0.5, b), (0.75, c), (1., 1.)], k, ease_in);
        let shift = Vec2::new(drift * sway(0.6, -0.3, 0.5), fall * sway(0.2, 0.5, 0.8));
        let turn = (spin * sway(0.4, -0.2, 0.6)).to_radians();
        c.begin(Group::Move(Affine::translate(shift) * Affine::rotate_about(turn, node.pivot)));
        c.picture(&Picture::of("props/feather"), WHOLE, node.size.to_rect(), Tint::None);
        c.end();
    };
    let mut node = Node::new(Kind::Prop, Size::new(width, width * 260. / 228.), look).placed(at.x, at.y);
    node.fades = Some((w.now + 20_000., 2000.));
    w.stage.put(node, Depth::Behind, w.now);
}

pub(crate) fn nap(play: &Play) {
    play.perform(|play| async move {
        let snores = play.with(|w| {
            w.act(Act::Sleep, None);
            w.snore(0.7, 0.3);
            let node = snores(w).placed(w.across(88.), w.g.at.y + 62.);
            w.stage.put(node, Depth::Top, w.now)
        });
        let _awake = play.at_the_end(move |play| {
            play.with(|w| {
                w.snore(0., 0.08);
                w.stage.remove(snores);
                if w.g.act == Act::Sleep {
                    w.act(Act::Idle, None);
                }
            });
        });
        play.wait(9000.).await;
        play.with(World::startle);
        play.say("naps", 2400.);
    });
}

pub(super) fn snores(w: &World) -> Node {
    let letters = [("z", 22.), ("z", 28.), ("Z", 34.)].map(|(z, size)| w.block(z, Font::new(Face::Sans, size, 800, 1.), 60., Align::Start));
    Node::new(Kind::Prop, Size::ZERO, move |node, w, c| {
        for (i, letter) in letters.iter().enumerate() {
            let age = node.age(w.now) - 900. * i as f64;
            if age < 0. {
                continue;
            }
            let k = age % 2700. / 2700.;
            c.begin(Group::Fade(along(&[(0., 0.), (0.2, 1.), (1., 0.)], k, ease_out)));
            let at = Point::new(44., -84.).to_vec2() * ease_out(k);
            c.text(letter, at.to_point(), &Ink { fill: WHITE.into(), edge: Some((INK, 4.)) });
            c.end();
        }
    })
}

const FAMILY_MS: f64 = 45_000.;
const HOP_MS: f64 = 380.;
const CHICK: Size = Size::new(52., 50.);

/// One of the goslings that race around their mother, peep and hop, and run off when she has had enough.
struct Gosling {
    id: Id,
    at: Point,
    /// Its way around her: where on the round it is, how wide that is and how fast it runs.
    angle: f64,
    radius: f64,
    speed: f64,
    dir: f64,
    walked: f64,
    hop: Option<f64>,
    /// The side it leaves on.
    away: Option<f64>,
    behind: bool,
    picture: Rc<Cell<usize>>,
}

pub(crate) fn goslings(play: &Play) {
    if play.with(|w| w.stage.find(Kind::Gosling).is_some()) {
        return;
    }
    play.perform(|play| async move {
        let side = play.with(|w| w.near_side());
        let out = play.with(|w| w.beyond(side));
        play.walk_to(out).await;
        play.aside(family(play.clone()));
        let back = play.with(|w| w.way_back_in(side));
        play.walk_to(back).await;
    });
}

async fn family(play: Play) {
    let mut all = play.with(|w| [0., 1., 2., 3.].map(|i| Gosling::hatch(i * FRAC_PI_2, w)));
    let until = play.now() + FAMILY_MS;
    loop {
        let gone = play.with(|w| {
            let leaving = w.now > until || !w.is_goose();
            all.iter_mut().for_each(|one| one.run(leaving, w));
            if !leaving && w.chance(w.dt * 2.2) {
                w.cue(Cue::Peep);
            }
            let gone = all.iter().all(|one| one.away.is_some() && !(-80. ..=w.size.width + 20.).contains(&one.at.x));
            if gone {
                all.iter().for_each(|one| w.stage.remove(one.id));
            }
            gone
        });
        if gone {
            return;
        }
        next_frame().await;
    }
}

impl Gosling {
    fn hatch(angle: f64, w: &mut World) -> Self {
        let at = Point::new(w.middle(), w.g.at.y + w.height() - CHICK.height);
        let picture = Rc::new(Cell::new(0));
        let shown = picture.clone();
        let mut node = Node::new(Kind::Gosling, CHICK, move |node, _, c| {
            const PICTURES: [&str; 4] = ["props/chick1", "props/chick2", "props/chick3", "props/chick4"];
            c.picture(&Picture::of(PICTURES[shown.get()]), WHOLE, node.size.to_rect(), Tint::None);
        })
        .placed(at.x, at.y);
        node.pivot = Point::new(CHICK.width / 2., CHICK.height);
        let id = w.stage.put(node, Depth::Behind, w.now);
        let (radius, speed) = (w.between(60., 115.), w.between(2.2, 3.8) * left_or_right(w));
        Self { id, at, angle, radius, speed, dir: 1., walked: 0., hop: None, away: None, behind: true, picture }
    }

    fn run(&mut self, leaving: bool, w: &mut World) {
        let (now, dt) = (w.now, w.dt);
        let mother = Point::new(w.middle() - CHICK.width / 2., w.g.at.y + w.height() - CHICK.height);
        let to = if leaving {
            let near = if self.at.x < w.size.width / 2. { -1. } else { 1. };
            self.at + Vec2::new(*self.away.get_or_insert(near) * 400., 0.)
        } else {
            if w.chance(dt * 0.7) {
                let turn = if w.chance(0.35) { -1. } else { 1. };
                self.speed = w.between(2., 4.4) * turn * self.speed.signum();
            }
            if w.chance(dt * 0.5) {
                self.radius = w.between(55., 125.);
            }
            if self.hop.is_none() && w.chance(dt * 0.45) {
                self.hop = Some(now);
            }
            self.angle += self.speed * dt;
            let (sin, cos) = self.angle.sin_cos();
            mother + Vec2::new(cos * 1.25, sin * 0.4) * self.radius
        };
        let way = to - self.at;
        let far = way.hypot();
        let stride = far.min(280. * dt);
        if far > 0.5 {
            self.at += way / far * stride;
            if way.x.abs() > 1. {
                self.dir = way.x.signum();
            }
        }
        self.walked += stride;
        self.hop = self.hop.filter(|since| now - since < HOP_MS);
        let lift = self.hop.map_or(0., |since| ((now - since) / HOP_MS * PI).sin() * 22.);
        self.picture.set(if self.hop.is_some() { 3 } else { [0, 1, 2, 1][(self.walked / 11.) as usize % 4] });
        let behind = self.at.y < mother.y;
        if behind != self.behind {
            self.behind = behind;
            w.stage.shift(self.id, if behind { Depth::Behind } else { Depth::Before });
        }
        if let Some(node) = w.stage.get_mut(self.id) {
            node.at = self.at - Vec2::new(0., lift);
            node.scale.x = self.dir;
        }
    }
}

/// One of the wild geese passing by, with its own way of bobbing up and down and beating its wings.
struct Bird {
    at: Vec2,
    drift: Vec2,
    bob: (f64, f64),
    flap: (f64, f64),
}

pub(crate) fn flock(play: &Play) {
    const FLIGHT_MS: f64 = 9000.;
    const SIZE: Size = Size::new(506., 358.);
    if play.with(|w| w.stage.find(Kind::Flock).is_some()) {
        return;
    }
    play.with(|w| {
        let birds = [(4., 2.), (3., 1.), (3., 3.), (2., 0.), (2., 4.)].map(|(x, y)| Bird {
            at: Vec2::new(x * 92., y * 52.),
            drift: Vec2::new(w.between(-14., 14.), w.between(8., 20.)),
            bob: (w.between(1100., 1900.), w.between(0., 1500.)),
            flap: (w.between(380., 600.), w.between(0., 500.)),
        });
        let way = left_or_right(w);
        let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
            let age = node.age(w.now);
            let k = age / FLIGHT_MS;
            let half = w.size.width / 2.;
            let middle = Vec2::new(half + way * mix(-1., 1., k) * (half + 260.), w.size.height * 0.04 + SIZE.height / 2. - 30. * k);
            c.begin(Group::Move(
                Affine::translate(middle) * Affine::scale_non_uniform(way * 0.8, 0.8) * Affine::translate(SIZE.to_vec2() / -2.),
            ));
            birds.iter().for_each(|bird| bird.draw(age, c));
            c.end();
        };
        let mut node = Node::new(Kind::Flock, Size::ZERO, look);
        node.ends = Some(w.now + FLIGHT_MS);
        w.stage.put(node, Depth::Top, w.now);
        w.sound("flock");
    });
    let me = play.clone();
    play.aside(async move {
        me.wait(2600.).await;
        if me.with(|w| w.busy()) {
            return;
        }
        me.with(World::honk);
        me.say("flocks", 2400.);
    });
}

impl Bird {
    fn draw(&self, age: f64, c: &mut dyn Canvas) {
        let k = ease_in_out(to_and_fro(age + self.bob.1, self.bob.0));
        let turn = mix(-3., 4., k).to_radians();
        c.begin(Group::Move(Affine::translate(self.at + self.drift * k) * Affine::rotate_about(turn, (69., 75.))));
        draw_sprite(if beat(age + self.flap.1, self.flap.0 / 2.) { 2 } else { 1 }, 4, 1., c);
        c.end();
    }
}

pub(crate) fn ceiling(play: &Play) {
    play.perform(|play| async move {
        let side = play.with(|w| w.near_side());
        let out = play.with(|w| w.beyond(side));
        play.walk_to(out).await;
        let middle = play.with(|w| {
            w.g.hanging = true;
            w.g.at.y = -w.height() - 5.;
            Point::new(w.size.width / 2. - 70., w.g.at.y)
        });
        let _down = play.at_the_end(|play| {
            play.with(|w| {
                if std::mem::take(&mut w.g.hanging) {
                    w.g.at.y = 40.;
                }
            });
        });
        play.walk_to(middle).await;
        play.say("ceilings", 2600.);
        play.wait(3000.).await;
        let out = play.with(|w| Point::new(w.beyond(-side).x, w.g.at.y));
        play.walk_to(out).await;
        let back = play.with(|w| {
            w.g.hanging = false;
            w.g.at.y = w.size.height * 0.4;
            w.way_back_in(-side)
        });
        play.walk_to(back).await;
    });
}

/// How often the button gets away before it gives in.
const PATIENCE: usize = 4;
/// Where the button flees to, from the left and from the bottom of the row.
const SPOTS: [(f64, f64); PATIENCE + 1] = [(150., 0.), (20., 50.), (165., 46.), (60., 54.), (160., 0.)];

/// A window with a question. One of its buttons would rather not be pressed.
struct Question {
    title: Block,
    text: Block,
    yes: Block,
    no: Block,
    size: Size,
    tries: usize,
    jumped: f64,
    /// The pointer was on the button when it moved last.
    over: bool,
}

impl Question {
    const LABEL: Font = Font::new(Face::Sans, 14., 600, 1.2);

    fn new(w: &World, question: String, yes: String, no: String) -> Self {
        let name = w.who.map(|who| w.settings.name(who)).unwrap_or_default();
        let title = w.block(name, Font::new(Face::Sans, 13., 650, 1.45), 312., Align::Start);
        let text = w.block(question, Font::new(Face::Sans, 17., 600, 1.45), 300., Align::Start);
        let [yes, no] = [yes, no].map(|label| w.block(label, Self::LABEL, 300., Align::Start));
        let size = Size::new(340., title.size.height + 16. + 18. + text.size.height + 6. + 92. + 16.);
        Self { title, text, yes, no, size, tries: 0, jumped: f64::MIN, over: false }
    }

    fn button(&self, label: &Block, (left, bottom): (f64, f64)) -> Rect {
        let size = label.size + Size::new(32., 18.);
        Rect::from_origin_size((20. + left, self.size.height - 16. - bottom - size.height), size)
    }

    fn agree(&self) -> Rect {
        self.button(&self.yes, (0., 0.))
    }

    fn refuse(&self) -> Rect {
        self.button(&self.no, SPOTS[self.tries])
    }

    fn flee(&mut self, now: f64) {
        self.tries += 1;
        self.jumped = now;
        if self.tries == PATIENCE {
            self.no = self.yes.clone();
        }
    }

    fn draw(&self, w: &World, c: &mut dyn Canvas) {
        let (ground, ink) = w.paper();
        let whole = self.size.to_rect();
        card(whole, 12., ground, c);
        c.begin(Group::Clip(whole.to_rounded_rect(12.).to_path(0.1)));
        let bar = self.title.size.height + 16.;
        c.fill(&Rect::new(0., 0., whole.x1, bar).to_path(0.1), &Color::from_rgba8(127, 120, 100, 41).into());
        c.text(&self.title, Point::new(14., 8.), &Ink::plain(ink));
        c.text(&self.text, Point::new(20., bar + 18.), &Ink::plain(ink));
        let tint = w.tint();
        let k = ease(part(w.now - self.jumped, 120.));
        let (from, to) = (SPOTS[self.tries.saturating_sub(1)], SPOTS[self.tries]);
        let spot = (mix(from.0, to.0, k), mix(from.1, to.1, k));
        let line = rgb(if w.is_dark() { 0x3d3a32 } else { 0xe7e1d4 });
        let meek = if self.tries == PATIENCE { tint } else { (line, ink) };
        for (label, rect, (ground, ink)) in [(&self.yes, self.agree(), tint), (&self.no, self.button(&self.no, spot), meek)] {
            c.fill(&rect.to_rounded_rect(rect.height() / 2.).to_path(0.1), &ground.into());
            c.text(label, rect.origin() + Vec2::new(16., 9.), &Ink::plain(ink));
        }
        c.end();
    }
}

pub(crate) fn dialog(play: &Play) {
    if play.with(|w| w.stage.find(Kind::Dialog).is_some()) {
        return;
    }
    let (id, question, reply, food) = play.with(|w| {
        let mut parts = w.deal("dialogs").into_iter();
        let mut next = || parts.next().unwrap_or_default();
        let question = Question::new(w, next(), next(), next());
        let (reply, food) = (next(), parts.next());
        let size = question.size;
        let x = held(w.between(40., w.size.width - 380.), 8., w.size.width - size.width - 8.);
        let y = held(w.between(60., w.size.height - 320.), 8., w.size.height - size.height - 60.);
        let buttons = vec![question.agree(), question.refuse()];
        let question = Rc::new(RefCell::new(question));
        let shown = question.clone();
        let mut node = Node::new(Kind::Dialog, size, move |_, w, c| shown.borrow().draw(w, c)).placed(x, y);
        node.cross = Some(Cross::Corner);
        node.loose = true;
        node.buttons = buttons;
        w.sound("ask");
        (w.stage.put(node, Depth::Behind, w.now), question, reply, food)
    });
    let flee = move |play: &Play, question: &RefCell<Question>| {
        play.with(|w| {
            let mut q = question.borrow_mut();
            q.flee(w.now);
            if w.is_booh() {
                w.sound("cackle");
            }
            if let Some(node) = w.stage.get_mut(id) {
                node.buttons[1] = q.refuse();
            }
        });
    };
    play.node(id, |node| {
        let asked = question.clone();
        node.hover = Some(Rc::new(move |play, at| {
            let (over, scared) = {
                let q = asked.borrow();
                let over = q.refuse().contains(at);
                (over, over && !q.over && q.tries < PATIENCE)
            };
            if scared {
                flee(play, &asked);
            }
            let mut q = asked.borrow_mut();
            q.over = if scared { q.refuse().contains(at) } else { over };
        }));
        node.tap = Some(Rc::new(move |play, at| {
            let agreed = {
                let q = question.borrow();
                q.tries == PATIENCE || q.agree().contains(at)
            };
            if !agreed {
                return flee(play, &question);
            }
            play.remove(id);
            match &food {
                Some(food) => feed(play, food, reply.clone()),
                None if !play.with(|w| w.open) => play.with(|w| w.shout(reply.as_str(), 2600.)),
                None => {}
            }
        }));
    });
}

const BITES: usize = 3;

fn feed(play: &Play, food: &str, reply: String) {
    let size = if food == "grain" { Size::new(70., 40.) } else { Size::new(56., 48.) };
    let eaten = Rc::new(Cell::new(0));
    let (shown, heaps) = (eaten.clone(), [1, 2, 3].map(|n| Picture::Ours(format!("props/{food}{n}").into())));
    let look = move |node: &Node, _: &World, c: &mut dyn Canvas| c.picture(&heaps[shown.get()], WHOLE, node.size.to_rect(), Tint::None);
    let (id, at, busy) = play.with(|w| {
        let x = w.middle() + left_or_right(w) * w.between(150., 260.);
        let y = w.g.at.y + w.height() - 40. + w.between(-40., 40.);
        let at = Point::new(held(x, 40., w.size.width - 120.), held(y, 120., w.size.height - 140.));
        let id = w.stage.put(Node::new(Kind::Prop, size, look).placed(at.x, at.y), Depth::Behind, w.now);
        (id, at, w.busy())
    });
    let clear_away = move |play: &Play, ms: f64| play.with(|w| w.stage.fade(id, w.now + ms, 1500.));
    if busy {
        return clear_away(play, 15_000.);
    }
    play.perform(move |play| async move {
        let _cleared = play.at_the_end(move |play| clear_away(play, 0.));
        play.wait(500.).await;
        let middle = at.x + size.width / 2.;
        let (dir, spot) = play.with(|w| {
            let dir = if middle > w.middle() { 1. } else { -1. };
            let low = w.reach_low();
            (dir, Point::new(middle - w.ahead(low, dir), at.y + size.height * 0.6 - low.y))
        });
        play.walk_to(spot).await;
        play.with(|w| w.g.dir = dir);
        for bite in 1..=BITES {
            // Only a new act starts from its first picture.
            play.act(Act::Idle, None);
            play.act(Act::Peck, None);
            play.wait(1300.).await;
            eaten.set(bite.min(2));
        }
        play.act(Act::Idle, None);
        play.with(|w| w.shout(reply, 2600.));
    });
}

/// Every other picture was taken somewhere off the screen and gets dragged in.
pub(crate) fn photo(play: &Play) {
    if play.with(|w| w.busy() || scraps::cluttered(w)) {
        return;
    }
    if play.with(|w| w.rng.bool()) {
        return scraps::fetch(play, false, snapshot);
    }
    play.with(|w| {
        const FLASH_MS: f64 = 500.;
        let mut flash = Node::new(Kind::Prop, Size::ZERO, |node, w, c| {
            let light = 0.75 * (1. - ease_out(part(node.age(w.now), FLASH_MS)));
            c.fill(&w.size.to_rect().to_path(0.1), &WHITE.with_alpha(light as f32).into());
        });
        flash.ends = Some(w.now + FLASH_MS);
        w.stage.put(flash, Depth::Top, w.now);
        w.act(Act::Honk, Some(900.));
        w.sound("paper");
        let x = w.g.at.x + if w.g.at.x < w.size.width / 2. { w.width() + 10. } else { -230. };
        let photo = snapshot(w).placed(x, w.g.at.y - 60.);
        let id = w.stage.put(photo, Depth::Behind, w.now);
        w.put_down(id);
        w.g.pause = 3500.;
    });
}

pub(super) fn snapshot(w: &mut World) -> Node {
    const SHOT: Rect = Rect::new(12., 12., 202., 192.);
    let who = w.who;
    let take = w.rng.usize(..4);
    let line = w.deal_text("photos");
    let line = w.block(line, Font::new(Face::Hand, 19., 400, 1.3), SHOT.width(), Align::Middle);
    let size = Size::new(214., SHOT.y1 + 10. + line.size.height + 14.);
    let look = move |node: &Node, w: &World, c: &mut dyn Canvas| {
        card(node.size.to_rect(), 0., WHITE, c);
        let shot = SHOT.to_path(0.1);
        c.begin(Group::Clip(shot.clone()));
        let sky = Gradient::new_linear((0., SHOT.y0), (0., SHOT.y1)).with_stops([rgb(0x8fc3d8), rgb(0xcfe3c0)]);
        c.fill(&shot, &sky.into());
        match who {
            // Ghosts do not show up in photographs.
            Some(Helper::Booh) => {}
            Some(Helper::Raccoon) => {
                c.begin(Group::Move(Affine::translate(SHOT.center() - Point::new(56., 60.))));
                raccoon::draw(&raccoon::sitting(["caught", "calm", "angry", "wave"][take]), &mut |_| {}, c);
                c.end();
            }
            _ => {
                let (col, row) = [(pose::HONK, 2), (pose::BLINK, 2), (pose::HISS, 2), (3, 4)][take];
                c.begin(Group::Move(Affine::translate(SHOT.center() - Point::new(69., 75.))));
                draw_sprite(col, row, 1., c);
                c.end();
            }
        }
        // A brown and a black veil thin out while the picture develops.
        let k = part(node.age(w.now), 4000.);
        if k < 1. {
            let brown = along(&[(0., 1.), (0.3, 1.), (1., 0.)], k, ease_out);
            let light = along(&[(0., 0.12), (0.3, 0.3), (1., 1.)], k, ease_out);
            c.fill(&shot, &rgb(0xf7e3b5).with_alpha((0.6 * brown) as f32).into());
            c.fill(&shot, &Color::BLACK.with_alpha((1. - light) as f32).into());
        }
        c.end();
        let x = (node.size.width - line.size.width) / 2.;
        c.text(&line, Point::new(x, SHOT.y1 + 10.), &Ink::plain(rgb(0x35322a)));
    };
    Node::new(Kind::Scrap, size, look).litter()
}

/// What she draws, as the way of the crayon for an angle from 0 to a full turn, between -1 and 1 each way.
const SHAPES: [fn(f64) -> Vec2; 7] = [flower, sun, house, heart, fish, spiral, star];

fn flower(a: f64) -> Vec2 {
    Vec2::from_angle(a) * (0.55 + 0.45 * (5. * a).cos())
}

fn sun(a: f64) -> Vec2 {
    Vec2::from_angle(a) * (0.8 + 0.2 * (12. * a).cos())
}

fn house(a: f64) -> Vec2 {
    let corners = [(-0.8, 1.), (-0.8, -0.1), (0., -0.9), (0.8, -0.1), (0.8, 1.), (-0.8, 1.)];
    polygon(corners.map(Vec2::from), a)
}

fn heart(a: f64) -> Vec2 {
    let y = 13. * a.cos() - 5. * (2. * a).cos() - 2. * (3. * a).cos() - (4. * a).cos();
    Vec2::new(16. * a.sin().powi(3), -y) / 17.
}

fn fish(a: f64) -> Vec2 {
    let (sin, cos) = a.sin_cos();
    Vec2::new(cos - sin * sin / SQRT_2, cos * sin * 1.3)
}

fn spiral(a: f64) -> Vec2 {
    Vec2::from_angle(a * 3.) * (a / 6.3)
}

fn star(a: f64) -> Vec2 {
    let i = (a / TAU * 10.).round();
    let r = if i % 2. == 1. { 0.42 } else { 1. };
    Vec2::from_angle(i * PI / 5. - FRAC_PI_2) * r
}

fn pentagram(a: f64) -> Vec2 {
    polygon([0., 1., 2., 3., 4., 5.].map(|k| Vec2::from_angle(k * 0.8 * PI - FRAC_PI_2)), a)
}

fn polygon(corners: [Vec2; 6], a: f64) -> Vec2 {
    let at = a / TAU * 5.;
    let i = (at as usize).min(4);
    corners[i].lerp(corners[i + 1], at - i as f64)
}

/// From where she holds the crayon to its tip.
const TIP: Vec2 = Vec2::new(9., 37.);
/// The tip of the crayon from the corner of her frame.
const DRAWS_AT: Vec2 = Vec2::new(137., 114.);
const POINTS: u32 = 40;

/// She draws with a crayon in her beak and walks the whole line for it.
pub(crate) fn scribble(play: &Play) {
    play.perform(|play| async move {
        let crayon = play.with(|w| {
            let look = |node: &Node, _: &World, c: &mut dyn Canvas| {
                c.picture(&Picture::of("props/crayon"), WHOLE, node.size.to_rect(), Tint::None);
            };
            let id = w.stage.put(Node::new(Kind::Crayon, Size::new(15., 52.), look), Depth::Before, w.now);
            w.take(id);
            id
        });
        let _put_away = play.at_the_end(move |play| {
            play.with(|w| {
                w.hum("crayon", 0., 0.08);
                w.stage.remove(crayon);
            });
        });
        let (shape, middle, size) = play.with(|w| {
            let shape = if w.wild() { pentagram } else { SHAPES[w.rng.usize(..SHAPES.len())] };
            let Size { width, height } = w.size;
            let size = (height * 0.17).min(width * 0.17).min(130.);
            let middle = Point::new(w.between(size + 170., width - size - 60.), w.between(size + 130., height - size - 90.));
            (shape, middle, size)
        });
        let spot = |i: u32| middle + shape(f64::from(i) / f64::from(POINTS) * TAU) * size - DRAWS_AT;
        play.walk_to(spot(0)).await;
        let line = Rc::new(RefCell::new(BezPath::new()));
        let drawn = line.clone();
        let scrawl = Node::new(Kind::Drawing, Size::ZERO, move |_, _, c| {
            c.stroke(&drawn.borrow(), &rgb(0xd1342b).with_alpha(0.85).into(), &round(7.));
        });
        let scrawl = play.put(scrawl, Depth::Ground);
        let _fades = play.at_the_end(move |play| play.with(|w| w.stage.fade(scrawl, w.now + 20_000., 2000.)));
        play.with(|w| {
            let errand = w.errand.as_mut().unwrap();
            (errand.steady, errand.pace) = (true, Some(190.));
            w.g.dir = 1.;
            w.hum("crayon", 0.6, 0.08);
        });
        for i in 1..=POINTS {
            walk_along(&play, spot(i), |w| {
                let tip = w.beak() + TIP;
                let mut line = line.borrow_mut();
                if line.elements().is_empty() { line.move_to(tip) } else { line.line_to(tip) }
            })
            .await;
        }
        play.with(|w| w.hum("crayon", 0., 0.08));
        if play.with(|w| w.wild()) { summon(&play, middle).await } else { play.say("drawings", 2600.) }
    });
}

/// On steroids the drawing is a pentagram, and something black climbs out of it.
async fn summon(play: &Play, middle: Point) {
    let at = middle - Vec2::new(69., 100.);
    let devil = play.put(Node::new(Kind::Prop, Size::new(138., 150.), devil).placed(at.x, at.y), Depth::Top);
    let _gone = play.at_the_end(move |play| play.with(|w| w.stage.fade(devil, w.now, 1200.)));
    play.sound("gust");
    play.wait(900.).await;
    play.with(|w| w.voice_of_hers(0.55));
    play.wait(900.).await;
    play.say("summons", 3200.);
    play.wait(3400.).await;
}

fn devil(node: &Node, w: &World, c: &mut dyn Canvas) {
    const RED: Color = rgb(0xff2a12);
    let k = part(node.age(w.now), 1400.);
    let grown = along(&[(0., 0.3), (0.6, 1.15), (1., 1.)], k, ease_out);
    let middle = node.pivot.to_vec2();
    c.begin(Group::Move(Affine::translate(middle) * Affine::scale(grown) * Affine::translate(-middle)));
    c.begin(Group::Fade(along(&[(0., 0.), (0.6, 1.), (1., 1.)], k, ease_out)));
    let figure = |tint, shift: Vec2, c: &mut dyn Canvas| {
        c.picture(&Picture::of("goose"), cell(pose::IDLE, 2), node.size.to_rect() + shift, tint);
    };
    for (far, faint) in [(15., 0.03), (9., 0.05), (4., 0.12)] {
        c.begin(Group::Fade(faint));
        for i in 0..8 {
            figure(Tint::Red, Vec2::from_angle(f64::from(i) * FRAC_PI_2 / 2.) * far, c);
        }
        c.end();
    }
    figure(Tint::Black, Vec2::ZERO, c);
    let eye = Rect::new(89., 22., 97., 30.);
    c.shadow(eye.inflate(2., 2.), 6., 6., RED);
    c.fill(&eye.to_rounded_rect(4.).to_path(0.1), &RED.into());
    c.end();
    c.end();
}

pub(crate) fn lights(play: &Play) {
    play.perform(|play| async move {
        play.errand(|e| e.pace = Some(300.));
        let dark = play.put(Node::new(Kind::Prop, Size::ZERO, darkness), Depth::Top);
        let _light = play.at_the_end(move |play| play.remove(dark));
        for _ in 0..3 {
            let spot = play.with(World::random_spot);
            play.walk_to(spot).await;
            play.wait(500.).await;
        }
        scare(&play);
    });
}

/// All that can be seen of him are his eyes.
fn darkness(node: &Node, w: &World, c: &mut dyn Canvas) {
    let age = node.age(w.now);
    c.begin(Group::Fade(ease_out(part(age, 350.))));
    c.fill(&w.size.to_rect().to_path(0.1), &rgb(0x04050c).with_alpha(0.94).into());
    let left = Vec2::new(w.middle() + w.g.dir * 22. - 9., w.g.at.y + 38.5);
    let open = along(&[(0., 1.), (0.92, 1.), (0.96, 0.1), (1., 1.)], age % 1900. / 1900., ease);
    for x in [0., 19.] {
        c.begin(Group::Move(Affine::translate(left + Vec2::new(x, 0.)) * Affine::scale_non_uniform(1., open)));
        c.shadow(Rect::new(-10., -12.5, 10., 12.5), 10., 14., Color::from_rgba8(255, 226, 120, 153));
        c.fill(&Ellipse::new((0., 0.), (6., 8.5), 0.).to_path(0.1), &rgb(0xfff6c9).into());
        c.end();
    }
    c.end();
}

pub(crate) fn vanish(play: &Play) {
    play.perform(|play| async move {
        let _seen = play.at_the_end(|play| play.with(|w| w.g.hidden = false));
        play.with(|w| w.g.hidden = true);
        play.wait(2600.).await;
        play.with(|w| {
            let Size { width, height } = w.size;
            w.g.dir = if w.pointer.x < width / 2. { 1. } else { -1. };
            let x = held(w.pointer.x - w.width() / 2. + w.g.dir * 90., 8., width - w.width() - 8.);
            w.g.at = Point::new(x, held(w.pointer.y - 60., 60., height - w.height() - 60.));
            w.g.hidden = false;
            w.honk();
        });
        play.say("returns", 2200.);
        play.wait(1200.).await;
    });
}

const PANE: Size = Size::new(480., 250.);
/// The hand he holds out, from the corner of his frame.
const FINGER: Vec2 = Vec2::new(97., 69.);

/// He breathes on the screen and writes into the fog.
pub(crate) fn fog(play: &Play) {
    play.perform(|play| async move {
        let at = play.with(|w| {
            let Size { width, height } = w.size;
            Point::new(w.between(120., width - PANE.width - 40.), w.between(80., height - PANE.height - 90.))
        });
        play.walk_to(at + Vec2::new(0., PANE.height / 2.) - FINGER).await;
        let wiped = Rc::new(Cell::new(0.));
        let pane = play.with(|w| {
            w.sound("gust");
            let node = steam(w, wiped.clone()).placed(at.x, at.y);
            w.stage.put(node, Depth::Ground, w.now)
        });
        let _clears = play.at_the_end(move |play| play.with(|w| w.stage.fade(pane, w.now + 9000., 2000.)));
        play.wait(900.).await;
        play.errand(|e| e.pace = Some(130.));
        play.sound("squeak");
        let end = Point::new(at.x + PANE.width - FINGER.x, play.with(|w| w.g.at.y));
        walk_along(&play, end, |w| wiped.set((w.g.at.x + FINGER.x - at.x).max(0.))).await;
        wiped.set(PANE.width);
    });
}

fn steam(w: &mut World, wiped: Rc<Cell<f64>>) -> Node {
    const MIST: Color = rgb(0xeef3f5);
    let word = w.deal_text("fogs");
    let word = w.block(word, Font::new(Face::Hand, 84., 400, 1.3), 2000., Align::Middle);
    Node::new(Kind::Drawing, PANE, move |node, w, c| {
        c.begin(Group::Fade(ease_out(part(node.age(w.now), 900.))));
        c.begin(Group::Move(Affine::scale_non_uniform(PANE.width, PANE.height)));
        let cloud = Gradient::new_radial((0.5, 0.5), 0.5).with_stops([(0.55, MIST.with_alpha(0.9)), (1., MIST.with_alpha(0.))]);
        c.fill(&Rect::new(0., 0., 1., 1.).to_path(0.1), &cloud.into());
        c.end();
        c.begin(Group::Erase);
        c.begin(Group::Clip(Rect::new(0., 0., wiped.get(), PANE.height).to_path(0.1)));
        let corner = (PANE.to_vec2() - word.size.to_vec2()) / 2.;
        c.text(&word, corner.to_point(), &Ink { fill: Color::BLACK.into(), edge: Some((Color::BLACK, 4.)) });
        c.end();
        c.end();
        c.end();
    })
}

pub(crate) fn giggle(play: &Play) {
    play.perform(|play| async move {
        let (side, spot) = play.with(|w| {
            let Size { width, height } = w.size;
            let side = if w.pointer.x < width / 2. { 1. } else { -1. };
            let x = held(w.pointer.x + side * 110. - w.width() / 2., 8., width - w.width() - 8.);
            (side, Point::new(x, held(w.pointer.y - 50., 60., height - w.height() - 60.)))
        });
        play.walk_to(spot).await;
        play.with(|w| {
            w.g.dir = side;
            w.act(Act::Giggle, Some(2400.));
            w.sound("giggle");
            let line = w.deal_text("giggles");
            w.whisper(line, 2400.);
        });
        play.wait(2400.).await;
    });
}

const VISITOR_SPEED: f64 = 260.;

/// The other one of the two, who drops in for a word.
struct Visitor {
    who: Helper,
    at: Point,
    dir: f64,
    goal: f64,
    walked: f64,
    moving: bool,
    pose: Pose,
    balloon: Option<Bubble>,
}

impl Visitor {
    fn step(&mut self, w: &World) {
        let way = self.goal - self.at.x;
        self.moving = way.abs() > 2.;
        if self.moving {
            let step = way.abs().min(VISITOR_SPEED * w.dt);
            self.dir = way.signum();
            self.at.x += self.dir * step;
            self.walked += step;
        }
        let flying = if beat(w.now, 220.) { "fly2" } else { "fly1" };
        self.pose.show(if self.moving { flying } else { "wave" }, w.now, false, false);
    }

    fn draw(&self, w: &World, c: &mut dyn Canvas) {
        c.begin(Group::Move(Affine::translate(self.at.to_vec2())));
        match self.who {
            Helper::Goose if self.moving => draw_sprite((self.walked / STRIDE * 8.) as u32 & 7, 0, self.dir, c),
            Helper::Goose => draw_sprite(pose::HONK, 2, self.dir, c),
            Helper::Booh => {
                ghost_shade(w.now, c);
                c.begin(Group::Move(
                    Affine::translate((40., w.floating())) * Affine::scale_non_uniform(self.dir, 1.) * Affine::translate((-40., 0.)),
                ));
                draw_ghost(&self.pose, w.now, false, c);
                c.end();
            }
            Helper::Raccoon => {
                let mut pose = raccoon::Pose::new(if self.moving { Stance::Fours } else { Stance::Upright }, "grin");
                pose.steps = self.moving.then_some(self.walked / raccoon::TROT);
                raccoon::facing(self.dir, c, |c| raccoon::draw(&pose, &mut |_| {}, c));
            }
        }
        c.end();
        if let Some(balloon) = &self.balloon {
            balloon.draw(w, &Speaker { who: self.who, at: self.at, dir: self.dir, size: 1., hanging: false, peek: None }, c);
        }
    }
}

pub(crate) fn visit(play: &Play) {
    play.perform(|play| async move {
        let (guest, side) = play.with(|w| {
            let who = if w.is_goose() { Helper::Booh } else { Helper::Goose };
            let side = -w.near_side();
            let Size { width, height } = frame_of(who);
            let (x, goal) =
                if side < 0. { (-width - 20., w.g.at.x - width - 70.) } else { (w.size.width + 20., w.g.at.x + w.width() + 70.) };
            let at = Point::new(x, w.g.at.y + w.height() - height);
            w.g.dir = side;
            let guest = Visitor { who, at, dir: -side, goal, walked: 0., moving: true, pose: Pose::still("fly1"), balloon: None };
            (Rc::new(RefCell::new(guest)), side)
        });
        let seen = guest.clone();
        let id = play.put(Node::new(Kind::Prop, Size::ZERO, move |_, w, c| seen.borrow().draw(w, c)), Depth::Top);
        play.aside(come_and_go(play.clone(), guest.clone(), id));
        let leaving = guest.clone();
        let _bye = play.at_the_end(move |play| {
            let mut guest = leaving.borrow_mut();
            guest.balloon = None;
            guest.goal = if side < 0. { -200. } else { play.with(|w| w.size.width) + 60. };
        });
        while guest.borrow().moving {
            next_frame().await;
        }
        let mut lines = play.with(|w| w.deal("visits")).into_iter();
        let mut next = || lines.next().unwrap_or_default();
        let (first, second, last) = (next(), next(), next());
        let say = |text| guest.borrow_mut().balloon = Some(play.with(|w| Bubble::new(w, text, &[])));
        say(first);
        play.wait(2400.).await;
        guest.borrow_mut().balloon = None;
        play.with(|w| {
            w.honk();
            w.shout(second, 2200.);
        });
        play.wait(2400.).await;
        say(last);
        play.wait(2200.).await;
    });
}

async fn come_and_go(play: Play, guest: Rc<RefCell<Visitor>>, id: Id) {
    loop {
        let gone = play.with(|w| {
            let mut guest = guest.borrow_mut();
            guest.step(w);
            !guest.moving && (guest.at.x <= -frame_of(guest.who).width || guest.at.x >= w.size.width)
        });
        if gone {
            return play.remove(id);
        }
        next_frame().await;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;
    use crate::goose::tests::{Paper, click, goose, settings, until};
    use crate::shell::{Cursor, Look};
    use crate::{Effect, Goose, Input};

    /// Somebody who does nothing but what she is told.
    pub(crate) fn obedient(helper: &str, mode: &str) -> Goose {
        let ids = Helper::ALL.into_iter().flat_map(|who| crate::pranks::of(who).iter().chain(crate::pranks::wild_of(who)));
        let off: serde_json::Map<_, _> = ids.chain(&["chase"]).map(|id| (id.to_string(), false.into())).collect();
        goose(json!({ "helper": helper, "mode": mode, "pranks": off }))
    }

    pub(crate) fn start(helper: &str, id: &str) -> Goose {
        let mut goose = obedient(helper, "normal");
        poke(&mut goose, id);
        goose
    }

    pub(crate) fn poke(goose: &mut Goose, id: &str) {
        goose.input(Input::Poke(format!("prank:{id}")));
    }

    pub(crate) fn count(goose: &Goose, kind: Kind) -> usize {
        goose.play.with(|w| w.stage.count(kind))
    }

    /// Lets time pass and draws every moment of it.
    pub(crate) fn watch(goose: &mut Goose, mut done: impl FnMut(&Goose) -> bool) -> bool {
        until(goose, |goose, _| {
            let mut paper = Paper::default();
            goose.draw(&mut paper);
            assert_eq!(paper.open, 0);
            done(goose)
        })
    }

    pub(crate) fn pass(goose: &mut Goose, ms: f64) {
        let end = goose.play.now() + ms;
        assert!(watch(goose, |goose| goose.play.now() >= end));
    }

    pub(crate) fn finish(goose: &mut Goose) {
        assert!(watch(goose, |goose| goose.play.with(|w| w.errand.is_none())));
    }

    fn act(goose: &Goose) -> Act {
        goose.play.with(|w| w.g.act)
    }

    fn says_something(goose: &Goose) -> bool {
        goose.play.with(|w| w.bubble.is_some())
    }

    #[test]
    fn feathers_lie_around_for_a_while_after_she_shook_herself() {
        let mut goose = start("goose", "feather");
        finish(&mut goose);
        assert_eq!(count(&goose, Kind::Prop), PLUMES);
        assert!(says_something(&goose));
        pass(&mut goose, 23_000.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn she_stops_shaking_when_she_is_interrupted() {
        let mut goose = start("goose", "feather");
        pass(&mut goose, 300.);
        assert_eq!(act(&goose), Act::Shake);
        goose.play.drop_everything();
        assert_eq!(act(&goose), Act::Idle);
    }

    #[test]
    fn a_nap_is_over_with_its_snoring() {
        let snore = |goose: &Goose| goose.play.with(|w| w.loops.get("snore").copied());
        for interrupted in [false, true] {
            let mut goose = start("goose", "nap");
            pass(&mut goose, 3000.);
            assert_eq!((act(&goose), snore(&goose), count(&goose, Kind::Prop)), (Act::Sleep, Some(0.7), 1));
            if interrupted {
                goose.play.drop_everything();
                assert_eq!(act(&goose), Act::Idle);
            } else {
                finish(&mut goose);
                assert_eq!(act(&goose), Act::Honk);
            }
            assert_eq!((snore(&goose), count(&goose, Kind::Prop)), (Some(0.), 0));
        }
    }

    #[test]
    fn everybody_snores_in_their_own_way() {
        for (helper, loud, silent) in [("goose", "snore", "snore-raccoon"), ("raccoon", "snore-raccoon", "snore")] {
            let mut goose = start(helper, "nap");
            pass(&mut goose, 3000.);
            let level = |goose: &Goose, name: &str| goose.play.with(|w| w.loops.get(name).copied().unwrap_or(0.));
            assert_eq!((level(&goose, loud), level(&goose, silent)), (0.7, 0.), "{helper}");
            finish(&mut goose);
            assert_eq!((level(&goose, loud), level(&goose, silent)), (0., 0.), "{helper}");
        }
    }

    #[test]
    fn four_goslings_stay_with_their_mother_until_they_run_off() {
        let mut goose = start("goose", "goslings");
        assert!(watch(&mut goose, |goose| count(goose, Kind::Gosling) == 4));
        goose.play.drop_everything();
        poke(&mut goose, "goslings");
        assert!(goose.play.with(|w| w.errand.is_none()));
        pass(&mut goose, 20_000.);
        goose.play.with(|w| {
            let far = |n: &Node| (n.at.x - w.middle()).abs();
            assert!(w.stage.iter().filter(|n| n.kind == Kind::Gosling).all(|n| far(n) < 400.));
        });
        assert!(watch(&mut goose, |goose| count(goose, Kind::Gosling) == 0));
    }

    #[test]
    fn she_calls_after_the_flock() {
        let mut goose = start("goose", "flock");
        poke(&mut goose, "flock");
        assert_eq!(count(&goose, Kind::Flock), 1);
        pass(&mut goose, 2700.);
        assert!(says_something(&goose));
        pass(&mut goose, 6400.);
        assert_eq!(count(&goose, Kind::Flock), 0);
    }

    #[test]
    fn she_comes_down_from_the_ceiling() {
        let up = |goose: &Goose| goose.play.with(|w| w.g.hanging);
        let mut goose = start("goose", "ceiling");
        assert!(watch(&mut goose, |goose| up(goose) && says_something(goose)));
        finish(&mut goose);
        assert!(!up(&goose));

        poke(&mut goose, "ceiling");
        assert!(watch(&mut goose, up));
        goose.play.drop_everything();
        assert_eq!((up(&goose), goose.play.with(|w| w.g.at.y)), (false, 40.));
    }

    #[test]
    fn a_drawing_stays_when_the_crayon_is_gone() {
        for interrupted in [false, true] {
            let mut goose = start("goose", "scribble");
            assert!(watch(&mut goose, |goose| count(goose, Kind::Drawing) == 1));
            pass(&mut goose, 1500.);
            assert_eq!(count(&goose, Kind::Crayon), 1);
            if interrupted {
                goose.play.drop_everything()
            } else {
                finish(&mut goose)
            }
            assert_eq!((count(&goose, Kind::Crayon), count(&goose, Kind::Drawing)), (0, 1));
            let mut paper = Paper::default();
            goose.draw(&mut paper);
            assert!(paper.longest > 50);
            pass(&mut goose, 22_100.);
            assert_eq!(count(&goose, Kind::Drawing), 0);
        }
    }

    #[test]
    fn a_drawing_can_be_wiped_off() {
        let mut goose = start("goose", "scribble");
        finish(&mut goose);
        crate::pranks::tidy_up(&goose.play);
        assert_eq!(count(&goose, Kind::Drawing), 0);
    }

    #[test]
    fn what_she_summons_goes_back_where_it_came_from() {
        for interrupted in [false, true] {
            let mut goose = obedient("goose", "steroids");
            poke(&mut goose, "scribble");
            assert!(watch(&mut goose, |goose| count(goose, Kind::Prop) == 1));
            if interrupted {
                goose.play.drop_everything()
            } else {
                finish(&mut goose)
            }
            pass(&mut goose, 1300.);
            assert_eq!(count(&goose, Kind::Prop), 0);
        }
    }

    #[test]
    fn every_drawing_fits_on_its_paper() {
        for shape in SHAPES.into_iter().chain([pentagram as fn(f64) -> Vec2]) {
            for i in 0..=POINTS {
                let Vec2 { x, y } = shape(f64::from(i) / f64::from(POINTS) * TAU);
                assert!(x.abs() < 1.1 && y.abs() < 1.1, "{x} {y}");
            }
        }
        assert!([house as fn(f64) -> Vec2, pentagram].iter().all(|shape| (shape(TAU) - shape(0.)).hypot() < 1e-9));
    }

    /// The middle of one of the buttons on the screen, or of the bar above them.
    fn on_the_dialog(goose: &Goose, button: Option<usize>) -> Point {
        goose.play.with(|w| {
            let node = w.stage.iter().find(|n| n.kind == Kind::Dialog).unwrap();
            node.at + button.map_or(Point::new(100., 15.), |i| node.buttons[i].center()).to_vec2()
        })
    }

    #[test]
    fn the_wrong_answer_gets_away_until_it_gives_in() {
        let mut goose = start("goose", "dialog");
        for _ in 0..PATIENCE {
            let at = on_the_dialog(&goose, Some(1));
            goose.input(Input::Pointer(at, Look::Arrow));
            goose.input(Input::Pointer(at, Look::Arrow));
            pass(&mut goose, 60.);
            assert!(on_the_dialog(&goose, Some(1)).distance(at) > 20.);
        }
        let at = on_the_dialog(&goose, Some(1));
        goose.input(Input::Pointer(at, Look::Arrow));
        assert_eq!(on_the_dialog(&goose, Some(1)), at);
        click(&mut goose, at);
        assert_eq!(count(&goose, Kind::Dialog), 0);
        assert!(says_something(&goose) || count(&goose, Kind::Prop) == 1);
    }

    #[test]
    fn there_is_one_question_at_a_time_and_it_can_be_moved() {
        let mut goose = start("booh", "dialog");
        poke(&mut goose, "dialog");
        assert_eq!(count(&goose, Kind::Dialog), 1);
        let (bar, yes) = (on_the_dialog(&goose, None), on_the_dialog(&goose, Some(0)));
        goose.input(Input::Pointer(yes, Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Hand);
        goose.input(Input::Pointer(bar, Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Grab);
        let to = Point::new(500., 300.);
        goose.input(Input::Press(bar));
        goose.input(Input::Pointer(to, Look::Arrow));
        goose.input(Input::Release(to));
        assert!(on_the_dialog(&goose, None).distance(to) < 1.);
        let yes = on_the_dialog(&goose, Some(0));
        click(&mut goose, yes);
        assert_eq!(count(&goose, Kind::Dialog), 0);
        assert!(says_something(&goose));
    }

    #[test]
    fn she_eats_what_she_is_given() {
        for food in ["bread", "grain"] {
            let mut goose = obedient("goose", "normal");
            feed(&goose.play, food, "Thanks.".into());
            assert!(watch(&mut goose, |goose| act(goose) == Act::Peck));
            finish(&mut goose);
            assert!(says_something(&goose));
            pass(&mut goose, 1600.);
            assert_eq!(count(&goose, Kind::Prop), 0);
        }
    }

    #[test]
    fn food_lies_around_while_she_is_busy_and_goes_when_she_is_interrupted() {
        let mut goose = start("goose", "ceiling");
        feed(&goose.play, "bread", String::new());
        pass(&mut goose, 14_000.);
        assert_eq!(count(&goose, Kind::Prop), 1);
        pass(&mut goose, 2600.);
        assert_eq!(count(&goose, Kind::Prop), 0);

        goose.play.drop_everything();
        feed(&goose.play, "bread", String::new());
        pass(&mut goose, 600.);
        goose.play.drop_everything();
        pass(&mut goose, 1600.);
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn a_photo_is_taken_on_the_spot_or_brought_along() {
        for helper in ["goose", "booh"] {
            let mut goose = obedient(helper, "normal");
            let (mut taken, mut brought) = (0, 0);
            while taken == 0 || brought == 0 {
                goose.play.with(|w| w.stage = Default::default());
                poke(&mut goose, "photo");
                if goose.play.with(|w| w.errand.is_some()) {
                    brought += 1;
                    finish(&mut goose);
                } else {
                    taken += 1;
                    assert_eq!(count(&goose, Kind::Prop), 1);
                    pass(&mut goose, 600.);
                }
                assert_eq!((count(&goose, Kind::Scrap), count(&goose, Kind::Prop)), (1, 0));
            }
        }
    }

    #[test]
    fn he_turns_the_lights_back_on() {
        let mut goose = start("booh", "lights");
        pass(&mut goose, 1000.);
        assert_eq!(count(&goose, Kind::Prop), 1);
        finish(&mut goose);
        assert_eq!((count(&goose, Kind::Prop), goose.play.with(|w| w.g.size)), (0, 2.8));

        poke(&mut goose, "lights");
        pass(&mut goose, 1000.);
        goose.play.drop_everything();
        assert_eq!(count(&goose, Kind::Prop), 0);
    }

    #[test]
    fn he_vanishes_and_comes_back_beside_the_pointer() {
        let gone = |goose: &Goose| goose.play.with(|w| w.g.hidden);
        let mut goose = start("booh", "vanish");
        goose.input(Input::Pointer(Point::new(1500., 500.), Look::Arrow));
        pass(&mut goose, 1000.);
        assert!(gone(&goose));
        finish(&mut goose);
        assert_eq!((gone(&goose), goose.play.with(|w| (w.middle(), w.g.dir))), (false, (1410., -1.)));

        poke(&mut goose, "vanish");
        pass(&mut goose, 100.);
        assert!(gone(&goose));
        goose.play.drop_everything();
        assert!(!gone(&goose));
    }

    #[test]
    fn the_fog_clears_in_the_end() {
        for interrupted in [false, true] {
            let mut goose = start("booh", "fog");
            assert!(watch(&mut goose, |goose| count(goose, Kind::Drawing) == 1));
            pass(&mut goose, 1500.);
            if interrupted {
                goose.play.drop_everything()
            } else {
                finish(&mut goose)
            }
            pass(&mut goose, 8900.);
            assert_eq!(count(&goose, Kind::Drawing), 1);
            pass(&mut goose, 2200.);
            assert_eq!(count(&goose, Kind::Drawing), 0);
        }
    }

    #[test]
    fn he_giggles_beside_the_pointer() {
        let mut goose = start("booh", "giggle");
        goose.input(Input::Pointer(Point::new(300., 500.), Look::Arrow));
        let mut heard = false;
        assert!(until(&mut goose, |goose, effects| {
            let giggle = |e: &Effect| matches!(e, Effect::Sound(Cue::Clip { name, .. }) if name == "giggle");
            heard |= effects.iter().any(giggle);
            act(goose) == Act::Giggle
        }));
        assert!(heard && says_something(&goose));
        assert!((goose.play.with(|w| w.middle()) - 410.).abs() < 3.);
        finish(&mut goose);
        assert_eq!(act(&goose), Act::Idle);
    }

    #[test]
    fn a_visitor_drops_in_for_a_word_and_leaves() {
        for helper in ["goose", "booh"] {
            for interrupted in [false, true] {
                let mut goose = start(helper, "visit");
                pass(&mut goose, 2000.);
                assert_eq!(count(&goose, Kind::Prop), 1);
                if interrupted {
                    goose.play.drop_everything()
                } else {
                    finish(&mut goose)
                }
                assert_eq!(count(&goose, Kind::Prop), 1);
                assert!(watch(&mut goose, |goose| count(goose, Kind::Prop) == 0));
            }
        }
    }

    #[test]
    fn whoever_is_pulled_from_the_ceiling_hangs_on_the_pointer() {
        for (helper, prank) in [("goose", "ceiling"), ("raccoon", "climb")] {
            for down in [20., 300.] {
                let mut goose = start(helper, prank);
                for _ in 0..7500 {
                    goose.step(16.);
                    goose.input(Input::Front(None));
                    if goose.play.with(|w| w.g.hanging && w.g.at.x > 300. && w.g.at.x < 1500.) {
                        break;
                    }
                }
                let at = Point::new(goose.play.with(|w| w.middle()), 70.);
                let to = at + Vec2::new(0., down);
                goose.input(Input::Pointer(at, Look::Arrow));
                assert_eq!(goose.cursor(), Cursor::Grab);
                goose.input(Input::Press(at));
                goose.input(Input::Pointer(to, Look::Arrow));
                assert!(!goose.play.with(|w| w.g.hanging));
                goose.input(Input::Release(to));
                assert_eq!(goose.cursor(), Cursor::Grab, "{helper} {down}");
            }
        }
    }

    #[test]
    fn she_pecks_twice_with_every_bite() {
        let mut goose = obedient("goose", "normal");
        feed(&goose.play, "bread", String::new());
        let mut pecks = 0;
        assert!(until(&mut goose, |goose, effects| {
            pecks += effects.iter().filter(|e| matches!(e, Effect::Sound(Cue::Clip { name, .. }) if name == "peck")).count();
            goose.play.with(|w| w.errand.is_none())
        }));
        assert_eq!(pecks, 2 * BITES);
    }

    #[test]
    fn the_goslings_run_off_when_somebody_takes_the_place_of_their_mother() {
        let mut goose = start("goose", "goslings");
        assert!(watch(&mut goose, |goose| count(goose, Kind::Gosling) == 4));
        goose.input(Input::Settings(Box::new(settings(json!({ "helper": "booh" })))));
        pass(&mut goose, 10_000.);
        assert_eq!(count(&goose, Kind::Gosling), 0);
    }
}
