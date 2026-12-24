use std::hash::{DefaultHasher, Hash, Hasher};

use goose_core::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape, Stroke, Vec2};
use goose_core::peniko::{Brush, Color, GradientKind};
use goose_core::{Block, Canvas, Group, Ink, Picture, Tint};

/// What has to be known about a group before the first thing in it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    /// The part of the screen it draws on, in pixels.
    pub bounds: Rect,
    /// How many things it draws, with 2 standing for any number above 1.
    pub things: u32,
    /// Something in it erases, which must not reach what lies below the group.
    pub cut: bool,
    /// Nothing has been drawn before it.
    pub first: bool,
}

/// Looks at a frame before it is painted.
pub struct Survey {
    pub groups: Vec<Span>,
    open: Vec<Open>,
    now: Affine,
    /// Where drawing leaves a mark.
    window: Rect,
    blank: bool,
    print: DefaultHasher,
}

struct Open {
    group: usize,
    was: (Affine, Rect),
    glow: bool,
}

impl Survey {
    pub fn new(now: Affine, screen: Rect) -> Self {
        Self { groups: vec![], open: vec![], now, window: screen, blank: true, print: DefaultHasher::new() }
    }

    /// The same number for two frames that look the same.
    pub fn print(&self) -> u64 {
        self.print.finish()
    }

    fn mark(&mut self, bounds: Rect, things: u32) {
        self.blank = false;
        if let Some(open) = self.open.last() {
            let bounds = self.now.transform_rect_bbox(bounds).intersect(self.window);
            self.groups[open.group].add(bounds, things);
        }
    }

    fn note(&mut self, numbers: &[f64]) {
        numbers.iter().for_each(|n| n.to_bits().hash(&mut self.print));
    }

    fn note_rect(&mut self, r: Rect) {
        self.note(&[r.x0, r.y0, r.x1, r.y1]);
    }

    fn note_color(&mut self, color: Color) {
        self.note(&color.components.map(f64::from));
    }

    fn note_path(&mut self, path: &BezPath) {
        for element in path {
            std::mem::discriminant(&element).hash(&mut self.print);
            let points: &[Point] = match element {
                PathEl::MoveTo(a) | PathEl::LineTo(a) => &[a],
                PathEl::QuadTo(a, b) => &[a, b],
                PathEl::CurveTo(a, b, c) => &[a, b, c],
                PathEl::ClosePath => &[],
            };
            points.iter().for_each(|p| self.note(&[p.x, p.y]));
        }
    }

    fn note_brush(&mut self, brush: &Brush) {
        match brush {
            Brush::Solid(color) => self.note_color(*color),
            Brush::Gradient(gradient) => {
                match gradient.kind {
                    GradientKind::Linear(l) => self.note(&[l.start.x, l.start.y, l.end.x, l.end.y]),
                    GradientKind::Radial(r) => {
                        let [from, to] = [r.start_radius, r.end_radius].map(f64::from);
                        self.note(&[r.start_center.x, r.start_center.y, from, r.end_center.x, r.end_center.y, to]);
                    }
                    GradientKind::Sweep(s) => self.note(&[s.center.x, s.center.y, s.start_angle.into(), s.end_angle.into()]),
                }
                for stop in gradient.stops.iter() {
                    self.note(&[stop.offset.into()]);
                    self.note(&stop.color.components.map(f64::from));
                }
            }
            Brush::Image(_) => {}
        }
    }
}

impl Span {
    fn add(&mut self, bounds: Rect, things: u32) {
        if bounds.is_zero_area() {
            return;
        }
        self.bounds = if self.things == 0 { bounds } else { self.bounds.union(bounds) };
        self.things = (self.things + things).min(2);
    }
}

impl Canvas for Survey {
    fn begin(&mut self, group: Group) {
        std::mem::discriminant(&group).hash(&mut self.print);
        let glow = matches!(group, Group::Glow);
        let was = (self.now, self.window);
        match group {
            Group::Move(by) => {
                self.note(&by.as_coeffs());
                self.now *= by;
            }
            Group::Clip(path) => {
                self.note_path(&path);
                self.window = self.window.intersect(self.now.transform_rect_bbox(path.bounding_box()));
            }
            Group::Fade(alpha) => self.note(&[alpha]),
            Group::Glow => {}
            Group::Erase => {
                if let Some(around) = self.open.last() {
                    self.groups[around.group].cut = true;
                }
            }
        }
        self.open.push(Open { group: self.groups.len(), was, glow });
        self.groups.push(Span { bounds: Rect::ZERO, things: 0, cut: false, first: self.blank });
    }

    fn end(&mut self) {
        0.hash(&mut self.print);
        let Open { group, was, glow } = self.open.pop().expect("a group to end");
        (self.now, self.window) = was;
        if let Some(around) = self.open.last()
            && !glow
        {
            let Span { bounds, things, .. } = self.groups[group];
            self.groups[around.group].add(bounds, things);
        }
    }

    fn fill(&mut self, path: &BezPath, brush: &Brush) {
        self.note_path(path);
        self.note_brush(brush);
        self.mark(path.bounding_box(), 1);
    }

    fn stroke(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke) {
        self.note_path(path);
        self.note_brush(brush);
        self.note(&[stroke.width, stroke.dash_offset]);
        self.note(&stroke.dash_pattern);
        // A sharp corner reaches out further than half the width.
        self.mark(path.bounding_box().inflate(stroke.width * 2., stroke.width * 2.), 1);
    }

    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color) {
        self.note_rect(rect);
        self.note(&[radius, blur]);
        self.note_color(color);
        self.mark(rect.inflate(blur * 1.5, blur * 1.5), 1);
    }

    fn picture(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint) {
        (picture, tint).hash(&mut self.print);
        self.note_rect(part);
        self.note_rect(into);
        self.mark(into, 1);
    }

    fn text(&mut self, block: &Block, at: Point, ink: &Ink) {
        (&block.text, block.font.face, block.font.weight, block.align, block.balance).hash(&mut self.print);
        self.note(&[block.font.size, block.font.lead, block.size.width, at.x, at.y]);
        self.note_brush(&ink.fill);
        if let Some((color, width)) = ink.edge {
            self.note_color(color);
            self.note(&[width]);
        }
        // Handwriting swings out of its line.
        let room = Vec2::splat(block.font.size * 0.5 + ink.edge.map_or(0., |(_, width)| width));
        let bounds = Rect::from_origin_size(at, block.size).inflate(room.x, room.y);
        self.mark(bounds, 1 + u32::from(ink.edge.is_some()));
    }
}

#[cfg(test)]
mod tests {
    use goose_core::kurbo::Rect;

    use super::*;

    const INK: Color = Color::from_rgb8(1, 2, 3);

    fn square(c: &mut dyn Canvas, x: f64) {
        c.fill(&Rect::new(x, 0., x + 10., 10.).to_path(0.1), &INK.into());
    }

    fn survey(draw: impl Fn(&mut dyn Canvas)) -> Survey {
        let mut survey = Survey::new(Affine::scale(2.), Rect::new(0., 0., 200., 200.));
        draw(&mut survey);
        survey
    }

    #[test]
    fn a_group_covers_everything_in_it() {
        let seen = survey(|c| {
            c.begin(Group::Fade(0.5));
            c.begin(Group::Move(Affine::translate((20., 0.))));
            square(c, 0.);
            c.end();
            square(c, 60.);
            c.end();
        });
        let bounds = seen.groups.iter().map(|g| (g.bounds, g.things)).collect::<Vec<_>>();
        assert_eq!(bounds, [(Rect::new(40., 0., 140., 20.), 2), (Rect::new(40., 0., 60., 20.), 1)]);
    }

    #[test]
    fn a_group_ends_where_its_clip_and_the_screen_do() {
        let seen = survey(|c| {
            c.begin(Group::Clip(Rect::new(5., 5., 500., 500.).to_path(0.1)));
            square(c, 0.);
            square(c, 95.);
            square(c, 300.);
            c.end();
        });
        assert_eq!(seen.groups[0].bounds, Rect::new(10., 10., 200., 20.));
    }

    #[test]
    fn a_glow_lies_apart_from_the_group_around_it() {
        let seen = survey(|c| {
            c.begin(Group::Fade(0.5));
            c.begin(Group::Glow);
            square(c, 0.);
            c.end();
            square(c, 60.);
            c.end();
        });
        assert_eq!((seen.groups[0].bounds, seen.groups[0].things), (Rect::new(120., 0., 140., 20.), 1));
    }

    #[test]
    fn a_group_knows_whether_anything_came_before_it() {
        let seen = survey(|c| {
            for _ in 0..2 {
                c.begin(Group::Glow);
                square(c, 0.);
                c.end();
            }
        });
        assert_eq!(seen.groups.iter().map(|g| g.first).collect::<Vec<_>>(), [true, false]);
    }

    #[test]
    fn only_the_group_right_around_an_eraser_is_cut() {
        let seen = survey(|c| {
            c.begin(Group::Fade(1.));
            c.begin(Group::Move(Affine::IDENTITY));
            c.begin(Group::Erase);
            c.end();
            c.end();
            c.end();
        });
        assert_eq!(seen.groups.iter().map(|g| g.cut).collect::<Vec<_>>(), [false, true, false]);
    }

    #[test]
    fn a_frame_is_known_again_until_something_moves() {
        let print = |x| survey(|c| square(c, x)).print();
        assert_eq!(print(1.), print(1.));
        assert_ne!(print(1.), print(1.5));
    }
}
