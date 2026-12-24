use std::f32::consts::TAU;
use std::vec::IntoIter;

use goose_core::kurbo::{Affine, BezPath, Cap, Join, PathEl, Point, Rect, Size, Stroke, Vec2};
use goose_core::peniko::color::{AlphaColor, Srgb};
use goose_core::peniko::{Brush, Color, Gradient, GradientKind};
use goose_core::{Align, Block, Canvas, Group, Ink, Picture, Tint};
use js_sys::Array;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasGradient, CanvasRenderingContext2d, HtmlCanvasElement};

use crate::letters::{Letters, another, css_font};
use crate::pictures::Pictures;
use crate::survey::{Span, Survey};

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = CanvasRenderingContext2d)]
    pub type Context;

    #[wasm_bindgen(method, setter = fillStyle)]
    fn set_fill(this: &Context, value: &JsValue);
    #[wasm_bindgen(method, setter = strokeStyle)]
    fn set_stroke(this: &Context, value: &JsValue);
    #[wasm_bindgen(method, setter)]
    fn set_direction(this: &Context, value: &str);
    #[wasm_bindgen(method, setter = imageSmoothingQuality)]
    fn set_smoothing(this: &Context, value: &str);
    #[wasm_bindgen(method, js_name = createConicGradient)]
    fn create_conic_gradient(this: &Context, angle: f64, x: f64, y: f64) -> CanvasGradient;
}

/// Pixels of a glow for each CSS pixel. Without a graphics card a browser needs milliseconds for every large light.
const GLOW_SCALE: f64 = 0.34;
// Far enough to the side that only the shadow of a shape reaches the screen.
const ASIDE: f64 = 20_000.;

pub fn context(canvas: &HtmlCanvasElement) -> Context {
    canvas.get_context("2d").ok().flatten().expect("every browser draws in 2d").unchecked_into()
}

/// The canvas over the page, and those a group is drawn on before it goes there.
pub struct Paper {
    sheets: Vec<Sheet>,
    /// The sheet that is drawn on, outside a glow.
    top: usize,
    /// Lies behind the canvas over the page.
    glow: Sheet,
    glowing: bool,
    /// Whether anything on the page glows.
    lit: bool,
    screen: Size,
    scale: f64,
    base: Affine,
    now: Affine,
    open: Vec<Open>,
    groups: IntoIter<Span>,
    /// Tells the frame on the screen from the next one. None if that is not finished.
    shown: Option<u64>,
    pub letters: Letters,
    pub pictures: Pictures,
}

struct Sheet {
    canvas: HtmlCanvasElement,
    ctx: Context,
    /// Where on the screen its corner is, in pixels.
    corner: Vec2,
}

impl Sheet {
    fn new(canvas: HtmlCanvasElement) -> Self {
        Self { ctx: context(&canvas), canvas, corner: Vec2::ZERO }
    }

    fn clear(&self, size: Size) {
        self.ctx.reset_transform().ok();
        self.ctx.clear_rect(0., 0., size.width, size.height);
    }
}

struct Open {
    was: Affine,
    /// How the sheet of the group goes onto the one below.
    lay: Option<Lay>,
    glow: bool,
}

struct Lay {
    size: Size,
    alpha: f64,
    erase: bool,
}

impl Paper {
    pub fn new(canvas: HtmlCanvasElement) -> Self {
        let glow = another(&canvas);
        glow.set_class_name("glow");
        canvas.before_with_node_1(&glow).expect("the canvas is on a page");
        Self {
            letters: Letters::new(&canvas),
            glow: Sheet::new(glow),
            glowing: false,
            lit: false,
            sheets: vec![Sheet::new(canvas)],
            top: 0,
            screen: Size::ZERO,
            scale: 1.,
            base: Affine::IDENTITY,
            now: Affine::IDENTITY,
            open: vec![],
            groups: vec![].into_iter(),
            shown: None,
            pictures: Pictures::default(),
        }
    }

    pub fn resize(&mut self, size: Size, scale: f64) {
        self.screen = (size * scale).round();
        self.scale = scale;
        self.base = Affine::scale(scale);
        for (canvas, size) in [(&self.sheets[0].canvas, self.screen), (&self.glow.canvas, (size * GLOW_SCALE).ceil())] {
            canvas.set_width(size.width as u32);
            canvas.set_height(size.height as u32);
        }
        self.repaint();
    }

    /// Paints the next frame even if it is the one already shown.
    pub fn repaint(&mut self) {
        self.shown = None;
    }

    /// Paints a frame, unless it looks like the last one. A goose at rest costs nothing that way.
    pub fn draw(&mut self, frame: &dyn Fn(&mut dyn Canvas)) {
        let mut survey = Survey::new(self.base, self.screen.to_rect());
        frame(&mut survey);
        let print = survey.print();
        if self.shown == Some(print) {
            return;
        }
        self.shown = Some(print);
        self.groups = survey.groups.into_iter();
        self.now = self.base;
        self.sheets[0].clear(self.screen);
        if std::mem::take(&mut self.lit) {
            self.glow.clear(self.screen);
        }
        self.aim();
        frame(self);
    }

    fn sheet(&self) -> &Sheet {
        if self.glowing { &self.glow } else { &self.sheets[self.top] }
    }

    fn ctx(&self) -> &Context {
        &self.sheet().ctx
    }

    fn aim(&self) {
        let sheet = self.sheet();
        put(&sheet.ctx, Affine::translate(-sheet.corner) * self.now);
    }

    fn trace(&self, path: &BezPath) {
        let ctx = self.ctx();
        ctx.begin_path();
        for element in path {
            match element {
                PathEl::MoveTo(p) => ctx.move_to(p.x, p.y),
                PathEl::LineTo(p) => ctx.line_to(p.x, p.y),
                PathEl::QuadTo(a, p) => ctx.quadratic_curve_to(a.x, a.y, p.x, p.y),
                PathEl::CurveTo(a, b, p) => ctx.bezier_curve_to(a.x, a.y, b.x, b.y, p.x, p.y),
                PathEl::ClosePath => ctx.close_path(),
            }
        }
    }

    /// Starts on an empty sheet for the part of the screen the group covers.
    fn add_sheet(&mut self, bounds: Rect) -> Size {
        let bounds = bounds.expand();
        self.top += 1;
        if self.top == self.sheets.len() {
            self.sheets.push(Sheet::new(another(&self.sheets[0].canvas)));
        }
        let sheet = &mut self.sheets[self.top];
        sheet.corner = bounds.origin().to_vec2();
        let canvas = &sheet.canvas;
        let (w, h) = (bounds.width() as u32, bounds.height() as u32);
        if canvas.width() < w || canvas.height() < h {
            canvas.set_width(canvas.width().max(w));
            canvas.set_height(canvas.height().max(h));
        } else {
            sheet.clear(bounds.size());
        }
        self.aim();
        bounds.size()
    }
}

impl Canvas for Paper {
    fn begin(&mut self, group: Group) {
        let span = self.groups.next().expect("the survey saw every group");
        let was = self.now;
        let glow = matches!(group, Group::Glow);
        self.ctx().save();
        let (mut alpha, mut erase) = (1., false);
        match group {
            Group::Move(by) => {
                self.now *= by;
                self.aim();
            }
            Group::Clip(path) => {
                self.trace(&path);
                self.ctx().clip();
            }
            Group::Fade(to) => alpha = to.clamp(0., 1.),
            Group::Erase => erase = true,
            Group::Glow => {
                if !span.first {
                    self.sheet().clear(self.screen);
                }
                self.glow.ctx.set_global_alpha(self.ctx().global_alpha());
                self.now = Affine::scale(GLOW_SCALE / self.scale) * self.now;
                (self.glowing, self.lit) = (true, true);
                self.aim();
            }
        }
        let lay = if !self.glowing && (erase || span.cut || (alpha < 1. && span.things > 1)) {
            Some(Lay { size: self.add_sheet(span.bounds), alpha, erase })
        } else {
            let ctx = self.ctx();
            ctx.set_global_alpha(ctx.global_alpha() * alpha);
            None
        };
        self.open.push(Open { was, lay, glow });
    }

    fn end(&mut self) {
        let Open { was, lay, glow } = self.open.pop().expect("a group to end");
        if let Some(Lay { size, alpha, erase }) = lay {
            self.top -= 1;
            let [below, sheet] = &self.sheets[self.top..=self.top + 1] else { unreachable!() };
            let ctx = &below.ctx;
            ctx.reset_transform().ok();
            ctx.set_global_alpha(ctx.global_alpha() * alpha);
            if erase {
                ctx.set_global_composite_operation("destination-out").ok();
            }
            let at = sheet.corner - below.corner;
            if !size.is_zero_area() {
                ctx.draw_image_with_html_canvas_element_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                    &sheet.canvas,
                    0.,
                    0.,
                    size.width,
                    size.height,
                    at.x,
                    at.y,
                    size.width,
                    size.height,
                )
                .ok();
            }
        }
        self.glowing &= !glow;
        self.ctx().restore();
        self.now = was;
    }

    fn fill(&mut self, path: &BezPath, brush: &Brush) {
        self.trace(path);
        let ctx = self.ctx();
        ctx.set_fill(&dye(ctx, brush));
        ctx.fill();
    }

    fn stroke(&mut self, path: &BezPath, brush: &Brush, stroke: &Stroke) {
        self.trace(path);
        let ctx = self.ctx();
        ctx.set_stroke(&dye(ctx, brush));
        ctx.set_line_width(stroke.width);
        ctx.set_miter_limit(stroke.miter_limit);
        ctx.set_line_cap(match stroke.start_cap {
            Cap::Butt => "butt",
            Cap::Round => "round",
            Cap::Square => "square",
        });
        ctx.set_line_join(match stroke.join {
            Join::Bevel => "bevel",
            Join::Miter => "miter",
            Join::Round => "round",
        });
        let dashes: Array = stroke.dash_pattern.iter().copied().map(JsValue::from).collect();
        ctx.set_line_dash(&dashes).ok();
        ctx.set_line_dash_offset(stroke.dash_offset);
        ctx.stroke();
    }

    fn shadow(&mut self, rect: Rect, radius: f64, blur: f64, color: Color) {
        let sheet = self.sheet();
        let ctx = &sheet.ctx;
        ctx.save();
        put(ctx, Affine::translate(-sheet.corner - Vec2::new(ASIDE, 0.)) * self.now);
        ctx.set_shadow_color(&css(color));
        ctx.set_shadow_offset_x(ASIDE);
        ctx.set_shadow_blur(blur * self.now.determinant().abs().sqrt());
        ctx.set_fill_style_str("#000");
        ctx.begin_path();
        ctx.round_rect_with_f64(rect.x0, rect.y0, rect.width(), rect.height(), radius).ok();
        ctx.fill();
        ctx.restore();
    }

    fn picture(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint) {
        let ctx = if self.glowing { &self.glow.ctx } else { &self.sheets[self.top].ctx };
        ctx.set_smoothing("high");
        self.pictures.draw(picture, part, into, tint, ctx);
    }

    fn text(&mut self, block: &Block, at: Point, ink: &Ink) {
        let layout = self.letters.layout(&block.text, block.font, block.size.width, block.balance);
        let ctx = self.ctx();
        ctx.set_font(&css_font(block.font));
        ctx.set_text_align("left");
        let tall = block.font.size * block.font.lead;
        let write = |put: &dyn Fn(&str, f64, f64)| {
            for (i, line) in layout.lines.iter().enumerate() {
                let spare = block.size.width - line.width;
                let x = match block.align {
                    Align::Middle => spare / 2.,
                    Align::Start if line.from_the_right => spare,
                    Align::Start => 0.,
                };
                ctx.set_direction(if line.from_the_right { "rtl" } else { "ltr" });
                put(&line.text, at.x + x, at.y + layout.stand + tall * i as f64);
            }
        };
        if let Some((color, width)) = ink.edge {
            ctx.set_stroke_style_str(&css(color));
            ctx.set_line_width(width);
            ctx.set_line_join("round");
            ctx.set_line_dash(&Array::new()).ok();
            write(&|text, x, y| _ = ctx.stroke_text(text, x, y));
        }
        ctx.set_fill(&dye(ctx, &ink.fill));
        write(&|text, x, y| _ = ctx.fill_text(text, x, y));
    }
}

fn put(ctx: &CanvasRenderingContext2d, at: Affine) {
    let [a, b, c, d, e, f] = at.as_coeffs();
    ctx.set_transform(a, b, c, d, e, f).ok();
}

fn dye(ctx: &Context, brush: &Brush) -> JsValue {
    match brush {
        Brush::Solid(color) => css(*color).into(),
        Brush::Gradient(gradient) => blend(ctx, gradient).into(),
        Brush::Image(_) => JsValue::UNDEFINED,
    }
}

fn blend(ctx: &Context, gradient: &Gradient) -> CanvasGradient {
    let mut length = 1.;
    let blend = match gradient.kind {
        GradientKind::Linear(l) => ctx.create_linear_gradient(l.start.x, l.start.y, l.end.x, l.end.y),
        GradientKind::Radial(r) => {
            let (from, to) = (r.start_center, r.end_center);
            ctx.create_radial_gradient(from.x, from.y, r.start_radius.into(), to.x, to.y, r.end_radius.into())
                .expect("no radius is negative")
        }
        // The browser always goes all the way round.
        GradientKind::Sweep(s) => {
            length = (s.end_angle - s.start_angle) / TAU;
            ctx.create_conic_gradient(s.start_angle.into(), s.center.x, s.center.y)
        }
    };
    for stop in gradient.stops.iter() {
        blend.add_color_stop(stop.offset * length, &css(stop.color.to_alpha_color::<Srgb>())).ok();
    }
    blend
}

fn css(color: AlphaColor<Srgb>) -> String {
    let [r, g, b, _] = color.to_rgba8().to_u8_array();
    format!("rgba({r}, {g}, {b}, {})", color.components[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_written_the_way_css_wants_it() {
        assert_eq!(css(Color::from_rgb8(252, 196, 25).with_alpha(0.25)), "rgba(252, 196, 25, 0.25)");
    }
}
