use goose_core::kurbo::{Affine, BezPath, Point, Rect, Stroke};
use goose_core::peniko::{Brush, Color};
use goose_core::{Block, Canvas, Group, Ink, Picture, Tint};

#[derive(Clone, Debug, PartialEq)]
pub enum Bounds {
    Move(Affine),
    Clip(BezPath),
    Fade(f64),
    Erase,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// `apart` when something inside cuts a piece out of the group, so what lies below must be kept safe.
    Begin {
        bounds: Bounds,
        apart: bool,
    },
    End,
    Fill {
        path: BezPath,
        brush: Brush,
    },
    Line {
        path: BezPath,
        brush: Brush,
        stroke: Stroke,
    },
    Shadow {
        rect: Rect,
        radius: f64,
        blur: f64,
        color: Color,
    },
    Picture {
        picture: Picture,
        part: Rect,
        into: Rect,
        tint: Tint,
    },
    Text {
        block: Block,
        at: Point,
        fill: Brush,
        edge: Option<(Color, f64)>,
    },
}

/// Everything drawn in one frame. A frame equal to the last one need not be painted.
#[derive(Debug, Default, PartialEq)]
pub struct Sketch {
    pub marks: Vec<Mark>,
    open: Vec<usize>,
}

impl Sketch {
    pub fn clear(&mut self) {
        self.marks.clear();
        self.open.clear();
    }
}

impl Canvas for Sketch {
    fn begin(&mut self, group: Group) {
        let bounds = match group {
            Group::Move(by) => Bounds::Move(by),
            Group::Clip(path) => Bounds::Clip(path),
            Group::Fade(alpha) => Bounds::Fade(alpha),
            Group::Erase => Bounds::Erase,
            // The graphics card paints a glow like anything else.
            Group::Glow => Bounds::Move(Affine::IDENTITY),
        };
        if let (Bounds::Erase, Some(&around)) = (&bounds, self.open.last())
            && let Mark::Begin { apart, .. } = &mut self.marks[around]
        {
            *apart = true;
        }
        self.open.push(self.marks.len());
        self.marks.push(Mark::Begin { bounds, apart: false });
    }

    fn end(&mut self) {
        self.open.pop();
        self.marks.push(Mark::End);
    }

    fn fill(&mut self, path: &BezPath, brush: &Brush) {
        self.marks.push(Mark::Fill { path: path.clone(), brush: brush.clone() });
    }

    fn stroke(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke) {
        self.marks.push(Mark::Line { path: path.clone(), brush: brush.clone(), stroke: stroke.clone() });
    }

    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color) {
        self.marks.push(Mark::Shadow { rect, radius, blur, color });
    }

    fn picture(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint) {
        self.marks.push(Mark::Picture { picture: picture.clone(), part, into, tint });
    }

    fn text(&mut self, block: &Block, at: Point, ink: &Ink) {
        self.marks.push(Mark::Text { block: block.clone(), at, fill: ink.fill.clone(), edge: ink.edge });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_group_around_a_cut_is_set_apart() {
        let mut sketch = Sketch::default();
        sketch.begin(Group::Fade(0.5));
        sketch.begin(Group::Move(Affine::IDENTITY));
        sketch.begin(Group::Erase);
        sketch.end();
        sketch.end();
        sketch.end();
        let apart: Vec<bool> =
            sketch.marks.iter().filter_map(|mark| if let Mark::Begin { apart, .. } = mark { Some(*apart) } else { None }).collect();
        assert_eq!(apart, [false, true, false]);
    }
}
