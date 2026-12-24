//! The speech bubbles: their outline, their place beside a head and what is in them.

use kurbo::{Affine, BezPath, Point, Rect, RoundedRect, Shape, Size, Stroke, Vec2};
use peniko::Color;

use crate::art::{INK, SHADE, WHITE, rgb};
use crate::canvas::{Align, Block, Canvas, Face, Font, Group, Ink};
use crate::figure::{art_left, frame_of};
use crate::mind::Peek;
use crate::motion::{ease_out, mix, part};
use crate::settings::Helper;
use crate::world::World;

const TAIL: f64 = 16.;
const LOUD: Font = Font::new(Face::Sans, 17., 700, 1.3);
const LABEL: Font = Font::new(Face::Sans, 14., 600, 1.2);
const WIDEST: f64 = 280.;
const POP_MS: f64 = 200.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// Whoever a bubble belongs to.
#[derive(Clone, Copy)]
pub(crate) struct Speaker {
    pub who: Helper,
    pub at: Point,
    pub dir: f64,
    pub size: f64,
    pub hanging: bool,
    pub peek: Option<Peek>,
}

pub(crate) struct Place {
    pub at: Point,
    pub side: Side,
    /// Where the tail points, measured along that side.
    tip: f64,
}

/// The outline of a bubble whose tail leaves the given side at `tip`, measured along that side.
pub(crate) fn outline(size: Size, side: Side, tip: f64) -> BezPath {
    let (w, h) = (size.width, size.height);
    let upright = matches!(side, Side::Left | Side::Right);
    let length = if upright { h } else { w };
    let c = (length * 0.3).min(22.);
    let half = (length / 2. - c).min(12.);
    let edges = [
        (Side::Top, [(c, 0.), (w - c, 0.)], (0., -1.), (w, 0.)),
        (Side::Right, [(w, c), (w, h - c)], (1., 0.), (w, h)),
        (Side::Bottom, [(w - c, h), (c, h)], (0., 1.), (0., h)),
        (Side::Left, [(0., h - c), (0., c)], (-1., 0.), (0., 0.)),
    ];
    let mut path = BezPath::new();
    path.move_to(edges[0].1[0]);
    for (i, (name, [a, b], (nx, ny), corner)) in edges.into_iter().enumerate() {
        if name == side {
            let way = (b.0 - a.0 + b.1 - a.1).signum();
            let at = |along: f64, out: f64| if upright { (a.0 + nx * out, along) } else { (along, a.1 + ny * out) };
            let root = tip.clamp(c + half, (length - c - half).max(c + half));
            let apex = at(tip.clamp(6., (length - 6.).max(6.)), TAIL);
            path.line_to(at(root - half * way, 0.));
            path.quad_to(at(root - 5. * way, 5.), apex);
            path.quad_to(at(root + 5. * way, 5.), at(root + half * way, 0.));
        }
        path.line_to(b);
        path.quad_to(corner, edges[(i + 1) % 4].1[0]);
    }
    path.close_path();
    path
}

/// Puts a bubble above the head, or beside it where there is no room, with the tail at the mouth.
pub(crate) fn seat(screen: Size, b: &Speaker, bubble: Size) -> Place {
    let (Size { width: bw, height: bh }, Size { width: w, height: h }) = (frame_of(b.who), bubble);
    let goose = b.who == Helper::Goose;
    let gap = TAIL + 2.;
    // She grows from her feet, so the head and the beak move away from that point as she gets bigger.
    // Sir Booh's picture has room above the halo, and that room grows with him.
    let foot = art_left(b.who, b.at.x, b.dir) + bw * 0.42;
    let top = b.at.y + bh - (bh - 4.) * b.size + if goose { 0. } else { 44. * (b.size - 1.) };
    let lips = match (goose, b.dir > 0.) {
        (true, true) => 100.,
        (true, false) => 16.,
        (false, _) => bw / 2. + b.dir * 14.,
    };
    let mouth = foot + (b.at.x + lips - foot) * b.size;
    let (left, right) = (foot - bw * 0.42 * b.size - gap, foot + bw * 0.58 * b.size + gap);
    let fits = |side: &Side| match side {
        Side::Left => right + w <= screen.width - 8.,
        Side::Right => left - w >= 8.,
        _ => top - gap - h >= 8. && !b.hanging,
    };
    let (front, back) = if b.dir > 0. { (Side::Left, Side::Right) } else { (Side::Right, Side::Left) };
    let sides: &[Side] = if b.peek == Some(Peek::Side) { &[front] } else { &[Side::Bottom, front, back] };
    let side = sides.iter().copied().find(fits).unwrap_or(Side::Bottom);
    if side == Side::Bottom {
        let x = (mouth - if b.dir > 0. { 44. } else { w - 44. }).clamp(8., (screen.width - w - 8.).max(8.));
        return Place { at: Point::new(x, (top - gap - h).max(8.)), side, tip: mouth - x };
    }
    let share = if b.hanging {
        -0.7
    } else if b.peek.is_some() {
        0.58
    } else {
        0.7
    };
    let level = b.at.y + bh - bh * share * b.size;
    let y = (level - h * 0.35).clamp(8., (screen.height - h - 8.).max(8.));
    Place { at: Point::new(if side == Side::Left { right } else { left - w }, y), side, tip: level - y }
}

impl Place {
    pub fn outline(&self, size: Size) -> BezPath {
        outline(size, self.side, self.tip)
    }
}

/// Something said out loud.
pub(crate) struct Bubble {
    text: Block,
    /// Ways to answer, each with its button.
    answers: Vec<(Block, Rect)>,
    pub size: Size,
    pub born: f64,
    pub until: Option<f64>,
}

impl Bubble {
    pub fn new(w: &World, text: String, answers: &[String]) -> Self {
        let text = w.set(text, LOUD, WIDEST, Align::Middle, true);
        let labels: Vec<Block> = answers.iter().map(|a| w.block(a.as_str(), LABEL, WIDEST, Align::Middle)).collect();
        let row = labels.iter().map(|l| l.size.width + 36.).sum::<f64>() - 8.;
        let inside = text.size.width.max(row);
        let mut x = 18. + (inside - row) / 2.;
        let top = 12. + text.size.height + 10.;
        let button = |label: Block| {
            let rect = Rect::from_origin_size((x, top), label.size + Size::new(28., 16.));
            x = rect.x1 + 8.;
            (label, rect)
        };
        let answers: Vec<_> = labels.into_iter().map(button).collect();
        let bottom = answers.first().map_or(12. + text.size.height, |(_, rect)| rect.y1);
        Self { text, answers, size: Size::new(inside + 36., bottom + 13.), born: w.now, until: None }
    }

    pub fn buttons(&self, at: Point) -> impl Iterator<Item = Rect> {
        self.answers.iter().map(move |(_, rect)| *rect + at.to_vec2())
    }

    pub fn draw(&self, w: &World, speaker: &Speaker, c: &mut dyn Canvas) {
        let place = seat(w.size, speaker, self.size);
        let k = ease_out(part(w.now - self.born, POP_MS));
        let middle = (self.size.to_vec2() / 2.).to_point();
        c.begin(Group::Move(
            Affine::translate(place.at.to_vec2() + middle.to_vec2())
                * Affine::scale(mix(0.6, 1., k))
                * Affine::translate(-middle.to_vec2()),
        ));
        c.begin(Group::Fade(k));
        c.shadow(self.size.to_rect() + Vec2::new(0., 4.), 22., 8., SHADE.with_alpha(0.28));
        let outline = place.outline(self.size);
        c.fill(&outline, &WHITE.into());
        c.stroke(&outline, &INK.into(), &Stroke::new(2.5).with_join(kurbo::Join::Round));
        let side = (self.size.width - self.text.size.width) / 2.;
        c.text(&self.text, Point::new(side, 12.), &Ink::plain(INK));
        let (tint, on_tint) = w.tint();
        for (i, (label, rect)) in self.answers.iter().enumerate() {
            let (ground, ink) = if i == 0 { (tint, on_tint) } else { (rgb(0xece9e2), INK) };
            let over = rect.contains(w.pointer - place.at.to_vec2());
            let ground = if over { dimmed(ground) } else { ground };
            c.fill(&RoundedRect::from_rect(*rect, rect.height() / 2.).to_path(0.1), &ground.into());
            c.text(label, rect.origin() + Vec2::new(14., 8.), &Ink::plain(ink));
        }
        c.end();
        c.end();
    }
}

/// A little darker, for a button under the pointer.
pub(crate) fn dimmed(color: Color) -> Color {
    let [r, g, b, a] = color.components;
    Color::new([r * 0.94, g * 0.94, b * 0.94, a])
}

impl World {
    pub(crate) fn speaker(&self) -> Speaker {
        Speaker {
            who: self.who.unwrap_or(Helper::Goose),
            at: self.g.at,
            dir: self.g.dir,
            size: self.g.size,
            hanging: self.g.hanging,
            peek: self.errand.as_ref().and_then(|e| e.peek),
        }
    }

    /// Nothing gets said without a sound: a honk from the goose, a hoot from Sir Booh.
    pub(crate) fn shout(&mut self, text: impl Into<String>, ms: f64) {
        self.speak();
        self.whisper(text, ms);
    }

    pub(crate) fn whisper(&mut self, text: impl Into<String>, ms: f64) {
        self.bubble = Some(Bubble { until: Some(self.now + ms), ..Bubble::new(self, text.into(), &[]) });
    }

    pub(crate) fn silent(&self) -> bool {
        self.bubble.is_none() && !self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size = Size::new(1000., 700.);

    fn her(x: f64, y: f64, dir: f64) -> Speaker {
        Speaker { who: Helper::Goose, at: Point::new(x, y), dir, size: 1., hanging: false, peek: None }
    }

    #[test]
    fn a_bubble_sits_above_the_head_with_its_tail_at_the_beak() {
        let size = Size::new(200., 60.);
        let place = seat(SCREEN, &her(400., 400., 1.), size);
        assert_eq!(place.side, Side::Bottom);
        assert_eq!(place.at.x + place.tip, 500.);
        assert_eq!(place.outline(size).bounding_box().y1, 60. + TAIL);
    }

    #[test]
    fn a_bubble_without_room_above_goes_beside_her_and_stays_on_the_screen() {
        let size = Size::new(200., 60.);
        assert_eq!(seat(SCREEN, &her(400., 20., 1.), size).side, Side::Left);
        let place = seat(SCREEN, &her(850., 20., 1.), size);
        assert_eq!(place.side, Side::Right);
        assert!(place.at.x + size.width < 850.);
    }
}
