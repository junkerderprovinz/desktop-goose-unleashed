//! One picture with everything a [`Canvas`] can do, to look at in every browser.

use std::f64::consts::TAU;

use goose_core::kurbo::{Affine, BezPath, Cap, Circle, Join, Point, Rect, RoundedRect, Shape, Size, Stroke, Vec2};
use goose_core::peniko::{Brush, Color, Gradient};
use goose_core::{Align, Block, Canvas, Face, Font, Group, Ink, Picture, Tint, Typesetter};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, ImageBitmap};

use crate::letters::Letters;
use crate::paper::Paper;

const INK: Color = Color::from_rgb8(0x23, 0x21, 0x1d);
const PAPER: Color = Color::from_rgb8(0xfb, 0xf6, 0xe6);
const GOLD: Color = Color::from_rgb8(0xfc, 0xc4, 0x19);
const RED: Color = Color::from_rgb8(0xd1, 0x34, 0x2b);
const SKY: Color = Color::from_rgb8(0x8f, 0xc3, 0xd8);
const SHADE: Color = Color::from_rgba8(40, 32, 20, 56);
const WHOLE: Rect = Rect::new(0., 0., 1., 1.);

#[wasm_bindgen]
pub struct Scene {
    paper: Paper,
}

#[wasm_bindgen]
impl Scene {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, width: f64, height: f64, scale: f64) -> Self {
        let mut paper = Paper::new(canvas);
        paper.resize(Size::new(width, height), scale);
        Self { paper }
    }

    pub fn draw(&mut self) -> Vec<String> {
        let letters = self.paper.letters.clone();
        self.paper.draw(&|c| {
            glow(c);
            figures(c);
            shapes(c);
            groups(c);
            texts(&letters, c);
        });
        self.paper.pictures.wanted()
    }

    pub fn picture(&mut self, name: String, picture: ImageBitmap) {
        self.paper.pictures.arrived(name, picture);
        self.paper.repaint();
    }
}

fn moved(by: Affine, c: &mut dyn Canvas, draw: impl FnOnce(&mut dyn Canvas)) {
    within(Group::Move(by), c, draw);
}

fn within(group: Group, c: &mut dyn Canvas, draw: impl FnOnce(&mut dyn Canvas)) {
    c.begin(group);
    draw(c);
    c.end();
}

fn goose(c: &mut dyn Canvas, at: Point, tint: Tint) {
    c.picture(&Picture::of("goose"), Rect::new(0., 0.2, 0.125, 0.3), Rect::from_origin_size(at, (138., 150.)), tint);
}

// Behind row 3: a light over a square, which goes out.
fn glow(c: &mut dyn Canvas) {
    let lit = Rect::new(640., 300., 700., 360.);
    c.fill(&lit.to_path(0.1), &RED.into());
    within(Group::Glow, c, |c| c.fill(&lit.to_path(0.1), &SKY.into()));
}

// Row 1: the goose as she is, muddy, furious and black, the other way round, see-through, and Sir Booh.
fn figures(c: &mut dyn Canvas) {
    for (i, tint) in [Tint::None, Tint::Muddy, Tint::Furious, Tint::Black].into_iter().enumerate() {
        goose(c, Point::new(10. + 130. * i as f64, 10.), tint);
    }
    moved(Affine::translate((680., 10.)) * Affine::scale_non_uniform(-1., 1.), c, |c| goose(c, Point::ZERO, Tint::None));
    within(Group::Fade(0.35), c, |c| goose(c, Point::new(660., 10.), Tint::None));
    c.picture(&Picture::of("booh/idle"), WHOLE, Rect::new(810., 30., 890., 142.), Tint::None);
}

// Row 2: a card with its shadow, the three gradients, lines with their caps, corners and dashes.
fn shapes(c: &mut dyn Canvas) {
    let card = Rect::new(20., 180., 150., 270.);
    c.shadow(card + Vec2::new(0., 10.), 12., 30., SHADE);
    c.fill(&RoundedRect::from_rect(card, 12.).to_path(0.1), &PAPER.into());
    moved(Affine::translate((85., 225.)) * Affine::rotate(0.3), c, |c| {
        c.shadow(Rect::new(-30., -20., 30., 20.), 4., 8., Color::BLACK);
        c.fill(&Rect::new(-30., -20., 30., 20.).to_path(0.1), &GOLD.into());
    });

    let across = Gradient::new_linear((180., 180.), (180., 270.)).with_stops([SKY, Color::from_rgb8(0xcf, 0xe3, 0xc0)]);
    c.fill(&Rect::new(180., 180., 270., 270.).to_path(0.1), &across.into());
    let glow = Gradient::new_radial((335., 225.), 45.).with_stops([(0., Color::WHITE), (0.5, RED), (1., RED.with_alpha(0.))]);
    c.fill(&Circle::new((335., 225.), 45.).to_path(0.1), &glow.into());
    let round = Gradient::new_sweep((435., 225.), 0., std::f32::consts::PI).with_stops([GOLD, RED]);
    c.fill(&Circle::new((435., 225.), 40.).to_path(0.1), &round.into());

    let corner = BezPath::from_svg("M0 60L25 0L50 60").expect("a path");
    for (i, (cap, join)) in [(Cap::Butt, Join::Miter), (Cap::Round, Join::Round), (Cap::Square, Join::Bevel)].into_iter().enumerate() {
        moved(Affine::translate((505. + 75. * i as f64, 195.)), c, |c| {
            c.stroke(&corner, &INK.into(), &Stroke::new(12.).with_caps(cap).with_join(join));
            c.stroke(&corner, &GOLD.into(), &Stroke::new(1.));
        });
    }
    let wave = BezPath::from_svg("M730 225Q750 170 770 225T810 225C830 260 860 260 880 190").expect("a path");
    c.stroke(&wave, &RED.into(), &Stroke::new(5.).with_caps(Cap::Round).with_dashes(4., [14., 10.]));
}

// Row 3: clips, a fade over things that overlap, holes that go through their own group and no further, and a red glow.
fn groups(c: &mut dyn Canvas) {
    let square = |c: &mut dyn Canvas, x: f64, y: f64, color: Color| c.fill(&Rect::new(x, y, x + 60., y + 60.).to_path(0.1), &color.into());
    let disc = |x: f64, y: f64, r: f64| Circle::new((x, y), r).to_path(0.1);

    within(Group::Clip(disc(65., 345., 45.)), c, |c| goose(c, Point::new(-10., 290.), Tint::None));
    within(Group::Fade(0.5), c, |c| {
        square(c, 140., 300., RED);
        square(c, 170., 330., SKY);
    });
    square(c, 260., 300., SKY);
    within(Group::Move(Affine::translate((20., 20.))), c, |c| {
        square(c, 260., 300., GOLD);
        within(Group::Erase, c, |c| c.fill(&disc(280., 320., 22.), &INK.into()));
    });
    within(Group::Fade(0.6), c, |c| {
        square(c, 380., 300., INK);
        square(c, 410., 330., INK);
        within(Group::Erase, c, |c| {
            within(Group::Fade(0.5), c, |c| c.fill(&disc(425., 345., 30.), &INK.into()));
            c.fill(&disc(425., 345., 15.), &INK.into());
        });
    });
    within(Group::Clip(Rect::new(500., 300., 590., 390.).to_path(0.1)), c, |c| {
        c.shadow(Rect::new(480., 280., 560., 360.), 10., 20., RED);
        within(Group::Fade(0.7), c, |c| {
            moved(Affine::translate((545., 345.)) * Affine::rotate(0.6), c, |c| {
                square(c, -30., -30., GOLD);
                c.stroke(&disc(0., 0., 40.), &INK.into(), &Stroke::new(4.));
            });
        });
    });
    within(Group::Fade(0.), c, |c| square(c, 640., 300., RED));

    moved(Affine::translate((700., 290.)) * Affine::scale(0.7), c, |c| goose(c, Point::ZERO, Tint::Red));
    moved(Affine::translate((800., 290.)) * Affine::scale(0.7), c, |c| {
        for i in 0..12 {
            let aside = Vec2::from_angle(f64::from(i) * TAU / 12.) * 7.;
            within(Group::Fade(0.15), c, |c| goose(c, aside.to_point(), Tint::Red));
        }
        goose(c, Point::ZERO, Tint::Black);
    });
}

struct Style<'a> {
    font: Font,
    align: Align,
    balance: bool,
    ink: &'a Ink,
}

fn write(letters: &Letters, text: &str, style: &Style, width: f64, at: Point, c: &mut dyn Canvas) {
    let &Style { font, align, balance, ink } = style;
    let size = letters.clone().measure(text, font, width, balance);
    c.stroke(&Rect::from_origin_size(at, size).to_path(0.1), &SKY.into(), &Stroke::new(1.));
    c.text(&Block { text: text.into(), font, align, balance, size }, at, ink);
}

// Rows 4 and 5: every face, then lines that are balanced, start on the right or have no spaces.
fn texts(letters: &Letters, c: &mut dyn Canvas) {
    let ink = &Ink::plain(INK);
    let plain = |font: Font| Style { font, align: Align::Start, balance: false, ink };
    let faces = [(Face::Sans, 400), (Face::Hand, 400), (Face::Serif, 800), (Face::Mono, 400), (Face::Spray, 400), (Face::Eerie, 400)];
    for (i, (face, weight)) in faces.into_iter().enumerate() {
        let style = plain(Font::new(face, 24., weight, 1.3));
        write(letters, &format!("{face:?} Honk!"), &style, 200., Point::new(20. + 148. * i as f64, 415.), c);
    }

    let bold = plain(Font::new(Face::Sans, 17., 700, 1.3));
    for (x, balance) in [(20., false), (230., true)] {
        let middle = Style { align: Align::Middle, balance, ..bold };
        write(letters, "I have your keys, and I am not giving them back today.", &middle, 200., Point::new(x, 470.), c);
    }
    let others = [
        ("אני אווזה, והמפתחות שלך (כולם!) אצלי.", 170., (440., 470.)),
        ("今日はパンを全部食べました。「ありがとう」と言ってください。", 170., (620., 470.)),
        ("ฉันกินขนมปังทั้งหมดแล้วและจะไม่คืนให้", 90., (800., 470.)),
        ("我把你的钥匙藏起来了，你永远也找不到。", 170., (20., 580.)),
        ("One\nTwo\n\nFour", 170., (210., 570.)),
        ("Hooooooooooooooooooooonk", 100., (290., 580.)),
    ];
    for (text, width, at) in others {
        write(letters, text, &bold, width, at.into(), c);
    }

    let edged = Ink { fill: Color::WHITE.into(), edge: Some((INK, 4.)) };
    write(letters, "Zzz", &Style { ink: &edged, ..plain(Font::new(Face::Sans, 40., 800, 1.)) }, 200., Point::new(420., 580.), c);
    let sunset: Brush = Gradient::new_linear((520., 580.), (680., 580.)).with_stops([RED, GOLD]).into();
    let sprayed = Ink { fill: sunset, edge: Some((INK, 3.)) };
    moved(Affine::rotate_about(-0.06, (520., 600.)), c, |c| {
        write(letters, "HONK", &Style { ink: &sprayed, ..plain(Font::new(Face::Spray, 48., 400, 1.)) }, 300., Point::new(520., 580.), c);
    });
}
