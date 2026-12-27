use std::borrow::Cow;

use kurbo::{Affine, BezPath, Point, Rect, Size, Stroke};
use peniko::{Brush, Color};

/// What the shell lends the goose to draw on. Coordinates are logical pixels.
pub trait Canvas {
    /// Everything up to the matching [`Canvas::end`] belongs to the group.
    fn begin(&mut self, group: Group);
    fn end(&mut self);
    fn fill(&mut self, path: &BezPath, brush: &Brush);
    fn stroke(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke);
    /// A soft shadow of a rounded rectangle.
    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color);
    /// Draws `part` of a picture, given in fractions of its size, into `into`.
    fn picture(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint);
    fn text(&mut self, block: &Block, at: Point, ink: &Ink);
}

pub enum Group {
    Move(Affine),
    Clip(BezPath),
    Fade(f64),
    /// Cuts what it draws out of the group around it.
    Erase,
    /// Light or darkness over everything drawn so far. Nothing in it has a sharp edge, so a shell may draw it
    /// coarsely and leave out what lies below.
    Glow,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Picture {
    /// A file of ours, by its path without the ending.
    Ours(Cow<'static, str>),
    /// One of the user's own memes.
    Own(usize),
    /// The screen behind her, as [`Input::Screenshot`](crate::Input::Screenshot) announced it.
    Screen,
}

impl Picture {
    pub const fn of(name: &'static str) -> Self {
        Self::Ours(Cow::Borrowed(name))
    }
}

/// How the colours of a picture change on the way to the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tint {
    #[default]
    None,
    /// A little darker, for what lies on the far side.
    Shaded,
    Muddy,
    Furious,
    Black,
    /// The same shape in one red, #d4140a. Faint copies of it make a glow.
    Red,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    /// Looks written by hand.
    Hand,
    Serif,
    Mono,
    Spray,
    Eerie,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Font {
    pub face: Face,
    pub size: f64,
    pub weight: u16,
    /// Line height as a multiple of the size.
    pub lead: f64,
}

impl Font {
    pub const fn new(face: Face, size: f64, weight: u16, lead: f64) -> Self {
        Self { face, size, weight, lead }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Align {
    /// The side the script starts from.
    #[default]
    Start,
    Middle,
}

/// Text broken into lines. Shells may keep their own layout of it, keyed by its fields.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub text: String,
    pub font: Font,
    pub align: Align,
    /// Lines of about the same length instead of a short last one.
    pub balance: bool,
    pub size: Size,
}

pub struct Ink {
    pub fill: Brush,
    /// An outline behind the letters, with its full width.
    pub edge: Option<(Color, f64)>,
}

impl Ink {
    pub fn plain(color: Color) -> Self {
        Self { fill: color.into(), edge: None }
    }
}

pub trait Typesetter {
    /// The size the text takes when no line gets wider than `width`.
    fn measure(&mut self, text: &str, font: Font, width: f64, balance: bool) -> Size;
}
