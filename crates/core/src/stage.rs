use std::rc::Rc;

use kurbo::{Affine, BezPath, Circle, Point, Rect, Shape, Size, Vec2};

use crate::art;
use crate::canvas::{Canvas, Group};
use crate::motion::{ease_out, mix, part};
use crate::world::{Play, World};

pub(crate) type Id = u32;

/// Her own place in the order of things on the stage.
pub(crate) const HER: Id = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Paper of any sort. There is only so much of it before she stops bringing more.
    Scrap,
    Stick,
    Egg,
    Ball,
    Duck,
    Crayon,
    Can,
    Pointer,
    Print,
    /// Something drawn on the screen, which tidying up wipes off.
    Drawing,
    Gosling,
    Flock,
    /// A window with a question, which counts as paper.
    Dialog,
    /// Belongs to a prank and goes with it.
    Prop,
}

/// Where a thing has its cross.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cross {
    Corner,
    /// On a disc of its own, for pictures.
    Disc,
    /// Outside the corner, only while the pointer is over the thing.
    Rim,
}

pub(crate) type Look = Rc<dyn Fn(&Node, &World, &mut dyn Canvas)>;
pub(crate) type Touch = Rc<dyn Fn(&Play, Point)>;

/// One thing on the stage. Its look draws it in a box of `size` that starts at 0, 0.
pub(crate) struct Node {
    pub id: Id,
    pub kind: Kind,
    pub at: Point,
    pub size: Size,
    /// The point it turns and grows around, inside its box.
    pub pivot: Point,
    /// In degrees.
    pub turn: f64,
    pub scale: Vec2,
    pub alpha: f64,
    pub born: f64,
    /// When it starts to fade and how long that takes.
    pub fades: Option<(f64, f64)>,
    pub ends: Option<f64>,
    pub cross: Option<Cross>,
    /// Can be dragged around with the pointer.
    pub loose: bool,
    /// Shows a picture the user brought along.
    pub brought: bool,
    pub tap: Option<Touch>,
    /// The parts that take a tap, if not all of it does.
    pub buttons: Vec<Rect>,
    pub hover: Option<Touch>,
    pub look: Look,
}

impl Node {
    pub fn new(kind: Kind, size: Size, look: impl Fn(&Node, &World, &mut dyn Canvas) + 'static) -> Self {
        Self {
            id: HER,
            kind,
            at: Point::ZERO,
            size,
            pivot: (size.to_vec2() / 2.).to_point(),
            turn: 0.,
            scale: Vec2::new(1., 1.),
            alpha: 1.,
            born: 0.,
            fades: None,
            ends: None,
            cross: None,
            loose: false,
            brought: false,
            tap: None,
            buttons: vec![],
            hover: None,
            look: Rc::new(look),
        }
    }

    pub fn placed(mut self, x: f64, y: f64) -> Self {
        self.at = Point::new(x, y);
        self
    }

    /// Stays until somebody takes it away.
    pub fn litter(mut self) -> Self {
        self.cross = Some(match self.kind {
            Kind::Scrap => Cross::Corner,
            _ => Cross::Rim,
        });
        self.loose = matches!(self.kind, Kind::Scrap | Kind::Stick | Kind::Duck | Kind::Ball);
        self
    }

    pub fn on_tap(mut self, tap: impl Fn(&Play, Point) + 'static) -> Self {
        self.tap = Some(Rc::new(tap));
        self
    }

    pub fn tap_at(&self, inside: Point) -> Option<Touch> {
        let there = self.buttons.is_empty() || self.buttons.iter().any(|b| b.contains(inside));
        self.tap.clone().filter(|_| there)
    }

    pub fn age(&self, now: f64) -> f64 {
        now - self.born
    }

    pub fn bounds(&self) -> Rect {
        Rect::from_origin_size(self.at, self.size)
    }

    fn place(&self) -> Affine {
        let pivot = self.pivot.to_vec2();
        Affine::translate(self.at.to_vec2() + pivot)
            * Affine::rotate(self.turn.to_radians())
            * Affine::scale_non_uniform(self.scale.x, self.scale.y)
            * Affine::translate(-pivot)
    }

    fn cross_box(&self) -> Option<Rect> {
        let right = self.size.width;
        Some(match self.cross? {
            Cross::Corner => Rect::new(right - 30., 2., right - 4., 28.),
            Cross::Disc => Rect::new(right - 38., 12., right - 12., 38.),
            Cross::Rim => Rect::new(right - 14., -10., right + 10., 14.),
        })
    }

    /// The boxes on the screen that take the pointer.
    pub fn reach(&self) -> impl Iterator<Item = Rect> {
        let whole = (self.loose || self.tap.is_some()).then(|| self.size.to_rect());
        let place = self.place();
        [whole, self.cross_box()].into_iter().flatten().map(move |r| place.transform_rect_bbox(r))
    }

    fn inside(&self, at: Point) -> Point {
        self.place().inverse() * at
    }

    fn draw(&self, w: &World, c: &mut dyn Canvas) {
        let faded = self.fades.map_or(0., |(from, ms)| part(w.now - from, ms));
        let alpha = self.alpha * (1. - faded);
        if alpha <= 0. {
            return;
        }
        c.begin(Group::Move(self.place()));
        if alpha < 1. {
            c.begin(Group::Fade(alpha));
        }
        (self.look)(self, w, c);
        if let Some(rect) = self.cross_box() {
            draw_cross(self, rect, w, c);
        }
        if alpha < 1. {
            c.end();
        }
        c.end();
    }

    /// Lets it spring up around its middle in its first moments.
    pub fn pop(&self, w: &World, c: &mut dyn Canvas, look: impl FnOnce(&mut dyn Canvas)) {
        let k = ease_out(part(self.age(w.now), 200.));
        let middle = self.size.to_vec2() / 2.;
        c.begin(Group::Move(Affine::translate(middle) * Affine::scale(mix(0.6, 1., k)) * Affine::translate(-middle)));
        c.begin(Group::Fade(k));
        look(c);
        c.end();
        c.end();
    }
}

pub(crate) enum Hit {
    Cross(Id),
    Thing(Id, Point),
}

/// Everything that lies or flies around, from the ground up.
#[derive(Default)]
pub(crate) struct Stage {
    nodes: Vec<Node>,
    /// How many of them are drawn before she is.
    behind: usize,
    last: Id,
}

/// Where a new thing goes.
#[derive(Clone, Copy)]
pub(crate) enum Depth {
    Ground,
    /// Right behind her.
    Behind,
    /// Right in front of her.
    Before,
    Top,
}

impl Stage {
    pub fn put(&mut self, mut node: Node, depth: Depth, now: f64) -> Id {
        self.last += 1;
        node.id = self.last;
        node.born = now;
        self.insert(node, depth);
        self.last
    }

    fn insert(&mut self, node: Node, depth: Depth) {
        let at = match depth {
            Depth::Ground => 0,
            Depth::Behind | Depth::Before => self.behind,
            Depth::Top => self.nodes.len(),
        };
        self.nodes.insert(at, node);
        self.behind += usize::from(matches!(depth, Depth::Ground | Depth::Behind));
    }

    pub fn shift(&mut self, id: Id, depth: Depth) {
        if let Some(node) = self.take(id) {
            self.insert(node, depth);
        }
    }

    fn take(&mut self, id: Id) -> Option<Node> {
        let at = self.nodes.iter().position(|n| n.id == id)?;
        self.behind -= usize::from(at < self.behind);
        Some(self.nodes.remove(at))
    }

    pub fn remove(&mut self, id: Id) {
        self.take(id);
    }

    pub fn get(&self, id: Id) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn get_mut(&mut self, id: Id) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn iter(&self) -> impl DoubleEndedIterator<Item = &Node> {
        self.nodes.iter()
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.nodes.iter_mut()
    }

    pub fn find(&self, kind: Kind) -> Option<Id> {
        self.nodes.iter().find(|n| n.kind == kind).map(|n| n.id)
    }

    pub fn count(&self, kind: Kind) -> usize {
        self.nodes.iter().filter(|n| n.kind == kind).count()
    }

    pub fn fade(&mut self, id: Id, from: f64, ms: f64) {
        if let Some(node) = self.get_mut(id) {
            node.fades = Some((from, ms));
        }
    }

    /// Clears away what has faded or had its time.
    pub fn sweep(&mut self, now: f64) {
        let over = |n: &Node| n.ends.is_some_and(|at| now >= at) || n.fades.is_some_and(|(from, ms)| now >= from + ms);
        let gone: Vec<Id> = self.nodes.iter().filter(|n| over(n)).map(|n| n.id).collect();
        gone.into_iter().for_each(|id| self.remove(id));
    }

    /// The topmost thing at a point, either among those behind her or among those in front.
    pub fn hit(&self, at: Point, behind: bool) -> Option<Hit> {
        let nodes = if behind { &self.nodes[..self.behind] } else { &self.nodes[self.behind..] };
        nodes.iter().rev().find_map(|n| {
            let inside = n.inside(at);
            if n.cross_box().is_some_and(|r| r.contains(inside)) {
                return Some(Hit::Cross(n.id));
            }
            ((n.loose || n.tap.is_some()) && n.size.to_rect().contains(inside)).then_some(Hit::Thing(n.id, inside))
        })
    }

    pub fn under(&self, at: Point) -> Option<(Id, Point, Touch)> {
        self.nodes.iter().rev().find_map(|n| {
            let inside = n.inside(at);
            let hover = n.hover.clone()?;
            n.size.to_rect().contains(inside).then_some((n.id, inside, hover))
        })
    }

    pub fn draw_behind(&self, w: &World, c: &mut dyn Canvas) {
        self.nodes[..self.behind].iter().for_each(|node| node.draw(w, c));
    }

    /// Draws what is in front of her, with the upper half of her beak over whatever she holds.
    pub fn draw_before(&self, w: &World, c: &mut dyn Canvas) {
        let held = w.errand.as_ref().and_then(|e| e.held);
        for node in &self.nodes[self.behind..] {
            node.draw(w, c);
            if held == Some(node.id) {
                w.draw_jaw(c);
            }
        }
    }
}

fn draw_cross(node: &Node, rect: Rect, w: &World, c: &mut dyn Canvas) {
    let at = node.inside(w.pointer);
    let disc = node.cross != Some(Cross::Corner);
    let over = node.size.to_rect().union(rect).contains(at);
    if node.cross == Some(Cross::Rim) && !over {
        return;
    }
    if disc {
        c.shadow(rect, rect.width() / 2., 6., art::SHADE);
        c.fill(&Circle::new(rect.center(), rect.width() / 2.).to_path(0.1), &art::WHITE.into());
    }
    let (m, r) = (rect.center(), 5.);
    let mut cross = BezPath::new();
    for (dx, dy) in [(r, r), (r, -r)] {
        cross.move_to(m - (dx, dy));
        cross.line_to(m + (dx, dy));
    }
    let ink = if node.kind == Kind::Dialog { w.paper().1 } else { art::INK };
    let ink = ink.with_alpha(if rect.contains(at) { 1. } else { 0.6 });
    c.stroke(&cross, &ink.into(), &kurbo::Stroke::new(1.8).with_caps(kurbo::Cap::Round));
}
