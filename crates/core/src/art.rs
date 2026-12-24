//! Small drawings and the colours they share.

use kurbo::{Affine, BezPath, Cap, Ellipse, Join, Rect, RoundedRect, Shape, Size, Stroke};
use peniko::{Brush, Color};

use crate::canvas::{Canvas, Group};

pub(crate) const WHITE: Color = Color::WHITE;
pub(crate) const INK: Color = Color::from_rgb8(0x23, 0x21, 0x1d);
pub(crate) const SHADE: Color = Color::from_rgba8(40, 32, 20, 56);

pub(crate) const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// A piece of a drawing, in the numbers of its own view box.
pub(crate) enum Bit {
    Fill(&'static str, u32, f64),
    Line(&'static str, u32, f64, f64),
}

use Bit::{Fill, Line};

pub(crate) struct Drawing {
    pub view: Size,
    pub bits: &'static [Bit],
}

impl Drawing {
    /// Draws it as large as fits into the box, in its middle.
    pub fn paint(&self, into: Rect, c: &mut dyn Canvas) {
        let k = (into.width() / self.view.width).min(into.height() / self.view.height);
        let corner = into.center() - self.view.to_vec2() * k / 2.;
        c.begin(Group::Move(Affine::translate(corner.to_vec2()) * Affine::scale(k)));
        for bit in self.bits {
            match *bit {
                Fill(d, color, alpha) => c.fill(&path(d), &faint(color, alpha)),
                Line(d, color, width, alpha) => c.stroke(&path(d), &faint(color, alpha), &round(width)),
            }
        }
        c.end();
    }
}

fn faint(color: u32, alpha: f64) -> Brush {
    rgb(color).with_alpha(alpha as f32).into()
}

pub(crate) fn path(d: &str) -> BezPath {
    BezPath::from_svg(d).expect("a drawing of ours")
}

pub(crate) fn round(width: f64) -> Stroke {
    Stroke::new(width).with_caps(Cap::Round).with_join(Join::Round)
}

pub(crate) fn card(rect: Rect, radius: f64, color: Color, c: &mut dyn Canvas) {
    c.shadow(rect + kurbo::Vec2::new(0., 10.), radius, 30., SHADE);
    c.fill(&RoundedRect::from_rect(rect, radius).to_path(0.1), &color.into());
}

pub(crate) const EGG: Drawing = Drawing {
    view: Size::new(44., 56.),
    bits: &[
        Fill("M7 52A15 3.5 0 0 0 37 52A15 3.5 0 0 0 7 52Z", 0x000000, 0.16),
        Fill("M22 3c9 0 17 15 17 28 0 12-7.5 20-17 20S5 43 5 31C5 18 13 3 22 3Z", 0xfbf3e2, 1.),
        Fill("M30 8c5 6 9 15 9 23 0 12-7.5 20-17 20-6 0-11-3-14-8 14 5 27-10 22-35Z", 0xe8dabf, 1.),
        Fill("M12.2 17.8A4 7 18 0 0 19.8 20.2A4 7 18 0 0 12.2 17.8Z", 0xffffff, 1.),
    ],
};

pub(crate) const STICK: Drawing = Drawing {
    view: Size::new(120., 34.),
    bits: &[
        Fill("M4 22 70 14l18-11 5 5-14 10 36-2c4 0 4 7 0 7L58 25 6 30c-5 0-6-7-2-8Z", 0x8a5a33, 1.),
        Fill("M6 27 58 21l57-1c2 0 2 3 0 3L58 25 6 30Z", 0x6b4426, 1.),
        Line("m22 23 14-2M66 18l10-1M92 19l9 0", 0xb98253, 2., 1.),
    ],
};

pub(crate) const ARROW: Drawing = Drawing {
    view: Size::new(20., 28.),
    bits: &[Fill("M2 2v20l5-4.5 3.5 8 3.5-1.5-3.5-8H17Z", 0xffffff, 1.), Line("M2 2v20l5-4.5 3.5 8 3.5-1.5-3.5-8H17Z", 0x1b1a17, 1.6, 1.)],
};

const PALM: &str = "M8.5 13V3.6c0-2.1 3-2.1 3 0V11c0-1.9 3-1.9 3 0v1c0-1.9 3-1.9 3 0v1.2c0-1.8 2.8-1.8 2.8 0v6.3c0 4-2.6 6.5-6.3 6.5h-1.6c-2.6 0-4.4-1.2-5.8-3.3l-3.3-5c-1.1-1.8 1.2-3.5 2.6-2Z";

pub(crate) const HAND: Drawing = Drawing {
    view: Size::new(24., 28.),
    bits: &[Fill(PALM, 0xffffff, 1.), Line(PALM, 0x1b1a17, 1.5, 1.), Line("M11.5 11v4.5M14.5 12v3.5M17.5 13.2v2.3", 0x1b1a17, 1.2, 1.)],
};

const BEAM: &str = "M2 2.5h3l1 1 1-1h3M2 25.5h3l1-1 1 1h3M6 3.5v21";

pub(crate) const IBEAM: Drawing =
    Drawing { view: Size::new(12., 28.), bits: &[Line(BEAM, 0xffffff, 3.4, 1.), Line(BEAM, 0x1b1a17, 1.5, 1.)] };

pub(crate) const SHADES: Drawing = Drawing {
    view: Size::new(44., 12.),
    bits: &[
        Fill("M0 0h44v3h-2v3h-2v3h-2v2H28V9h-2V6h-2V3h-4v3h-2v3h-2v2H6V9H4V6H2V3H0Z", 0x14130f, 1.),
        Fill("M6 3h3v2H6Zm3 2h3v2H9Zm19-2h3v2h-3Zm3 2h3v2h-3Z", 0xffffff, 1.),
    ],
};

pub(crate) const CHART: Drawing = Drawing {
    view: Size::new(220., 150.),
    bits: &[
        Line("M0 30h220M0 60h220M0 90h220M0 120h220M44 0v150M88 0v150M132 0v150M176 0v150", 0xffffff, 1., 0.18),
        Line("m8 132 40-22 26 14 44-46 24 12 46-58", 0xfcc419, 9., 1.),
        Fill("m170 20 34-8-4 35Z", 0xfcc419, 1.),
    ],
};

const WEB: &str = "M18 34c-2.4 0-3.7-2-4.2-4.6L2.6 14.8c-1.8-2.6 1-5.2 3.6-3.6Q12.5 14.3 16 5.2c.7-2.7 3.3-2.7 4 0q3.5 9.1 9.8 6c2.6-1.6 5.4 1 3.6 3.6L22.2 29.4C21.7 32 20.4 34 18 34Z";

/// A webbed foot, toes up, in a box of 30 by 30. The web thins out as the mud wears off.
pub(crate) fn footprint(wet: f64, splashes: &[(f64, f64, f64)], c: &mut dyn Canvas) {
    let mud = rgb(0x5c3a1e);
    c.begin(Group::Move(Affine::scale(30. / 36.)));
    c.fill(&path(WEB), &mud.with_alpha((0.35 + wet).min(1.) as f32).into());
    c.stroke(&path("M18 31 5 13.2M18 31V5.5M18 31l13-17.8"), &rgb(0x2f1d0e).into(), &round(2.8));
    c.fill(&Ellipse::new((18., 31.), (2.8, 2.4), 0.).to_path(0.1), &rgb(0x2f1d0e).into());
    if wet > 0.45 {
        c.stroke(&path("M9.5 16.5q3 .4 4.6-1.5M21.5 15q1.8 2 4.7 1.5"), &rgb(0xb5926a).with_alpha(0.75).into(), &round(1.2));
        for &(x, y, r) in splashes {
            c.fill(&Ellipse::new((x, y), (r, r), 0.).to_path(0.1), &mud.into());
        }
    }
    c.end();
}
