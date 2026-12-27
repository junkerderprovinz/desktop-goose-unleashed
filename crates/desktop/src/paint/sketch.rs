use goose_core::kurbo::{Affine, BezPath, Join, Point, Rect, Shape, Size, Stroke};
use goose_core::peniko::{Brush, Color};
use goose_core::{Block, Canvas, Group, Ink, Picture, Tint};

use super::Tiles;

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

    /// Where on the screen something is drawn, in pixels. Rather too much than too little.
    pub fn tiles(&self, scale: f64, screen: Size) -> Tiles {
        let mut tiles = Tiles::default();
        let mut open = vec![];
        let (mut now, mut clip) = (Affine::scale(scale), screen.to_rect());
        for mark in &self.marks {
            let area = match mark {
                Mark::Begin { bounds, .. } => {
                    open.push((now, clip));
                    match bounds {
                        Bounds::Move(by) => now *= *by,
                        Bounds::Clip(path) => clip = clip.intersect(now.transform_rect_bbox(path.bounding_box())),
                        Bounds::Fade(_) | Bounds::Erase => {}
                    }
                    continue;
                }
                Mark::End => {
                    (now, clip) = open.pop().expect("a group that began");
                    continue;
                }
                Mark::Fill { path, .. } => path.bounding_box(),
                Mark::Line { path, stroke, .. } => {
                    let tip = if stroke.join == Join::Miter { stroke.miter_limit } else { 1. };
                    let reach = stroke.width / 2. * tip;
                    path.bounding_box().inflate(reach, reach)
                }
                Mark::Shadow { rect, blur, .. } => rect.inflate(blur * 1.5, blur * 1.5),
                Mark::Picture { into, .. } => *into,
                Mark::Text { block, at, edge, .. } => {
                    // Slanted letters lean out of their box.
                    let reach = block.font.size / 2. + edge.map_or(0., |(_, width)| width);
                    Rect::from_origin_size(*at, block.size).inflate(reach, reach)
                }
            };
            tiles.cover(now.transform_rect_bbox(area).inflate(1., 1.).intersect(clip), screen);
        }
        tiles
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

    const SCREEN: Size = Size::new(1280., 1280.);

    fn covered(scale: f64, draw: impl FnOnce(&mut Sketch)) -> Vec<Rect> {
        let mut sketch = Sketch::default();
        draw(&mut sketch);
        sketch.tiles(scale, SCREEN).boxes()
    }

    fn square(x: f64, y: f64, side: f64) -> BezPath {
        Rect::new(x, y, x + side, y + side).to_path(0.1)
    }

    fn red() -> Brush {
        Color::from_rgb8(209, 52, 43).into()
    }

    #[test]
    fn an_empty_sketch_covers_nothing() {
        assert_eq!(covered(1., |_| {}), []);
    }

    #[test]
    fn a_shape_covers_the_pixels_it_lands_on() {
        let boxes = covered(2., |c| {
            c.begin(Group::Move(Affine::translate((100., 0.))));
            c.fill(&square(30., 0., 20.), &red());
            c.end();
            c.fill(&square(0., 200., 20.), &red());
        });
        assert_eq!(boxes, [Rect::new(256., 0., 384., 128.), Rect::new(0., 384., 128., 512.)]);
    }

    #[test]
    fn nothing_beside_a_clip_is_covered() {
        let boxes = covered(1., |c| {
            c.begin(Group::Clip(square(0., 0., 100.)));
            c.fill(&square(0., 0., 1000.), &red());
            c.end();
        });
        assert_eq!(boxes, [Rect::new(0., 0., 128., 128.)]);
    }

    #[test]
    fn a_line_covers_its_whole_width_and_a_shadow_its_blur() {
        let line = covered(1., |c| c.stroke(&square(140., 140., 100.), &red(), &Stroke::new(30.)));
        assert_eq!(line, [Rect::new(0., 0., 256., 128.), Rect::new(0., 128., 256., 256.)]);
        let shadow = covered(1., |c| c.shadow(Rect::new(140., 140., 240., 240.), 4., 20., Color::BLACK));
        assert_eq!(shadow, [Rect::new(0., 0., 384., 128.), Rect::new(0., 128., 384., 256.), Rect::new(0., 256., 384., 384.)]);
    }
}
