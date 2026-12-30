use std::borrow::Cow;
use std::collections::HashMap;

use goose_core::kurbo::{Rect, Size};
use goose_core::{Picture, Tint};
use wasm_bindgen::Clamped;
use web_sys::{HtmlCanvasElement, ImageBitmap, ImageData};

use crate::letters::another;
use crate::paper::{Context, context};
use crate::tint::recolour;

/// The pictures that have arrived so far.
#[derive(Default)]
pub struct Pictures {
    ours: HashMap<Cow<'static, str>, Option<ImageBitmap>>,
    own: Vec<ImageBitmap>,
    /// Recoloured parts, by what they are of and where it starts and ends.
    tinted: HashMap<(Picture, Tint, [u64; 4]), HtmlCanvasElement>,
    /// Asked for since the last [`Pictures::wanted`].
    wanted: Vec<String>,
}

impl Pictures {
    pub fn wanted(&mut self) -> Vec<String> {
        std::mem::take(&mut self.wanted)
    }

    pub fn ask(&mut self, name: Cow<'static, str>) {
        if !self.ours.contains_key(&name) {
            self.wanted.push(name.to_string());
            self.ours.insert(name, None);
        }
    }

    pub fn arrived(&mut self, name: String, picture: ImageBitmap) {
        self.ours.insert(name.into(), Some(picture));
    }

    /// It did not make it here, so whoever needs it asks again.
    pub fn missed(&mut self, name: &str) {
        self.ours.remove(name);
    }

    pub fn bring(&mut self, own: Vec<ImageBitmap>) {
        self.own = own;
        self.tinted.retain(|(picture, ..), _| !matches!(picture, Picture::Own(_)));
    }

    fn get(&mut self, picture: &Picture) -> Option<&ImageBitmap> {
        match picture {
            Picture::Ours(name) => {
                self.ask(name.clone());
                self.ours[name].as_ref()
            }
            Picture::Own(i) => self.own.get(*i),
            // No page gets to see what is behind it.
            Picture::Screen => None,
        }
    }

    /// Draws `part` of the picture once it is there.
    pub fn draw(&mut self, picture: &Picture, part: Rect, into: Rect, tint: Tint, ctx: &Context) {
        let Some(bitmap) = self.get(picture) else { return };
        let size = Size::new(bitmap.width().into(), bitmap.height().into());
        let from = Rect::new(part.x0 * size.width, part.y0 * size.height, part.x1 * size.width, part.y1 * size.height);
        let (x, y, w, h) = (into.x0, into.y0, into.width(), into.height());
        if tint == Tint::None {
            ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
                bitmap,
                from.x0,
                from.y0,
                from.width(),
                from.height(),
                x,
                y,
                w,
                h,
            )
            .ok();
            return;
        }
        let key = (picture.clone(), tint, [part.x0, part.y0, part.x1, part.y1].map(f64::to_bits));
        if !self.tinted.contains_key(&key) {
            let baked = bake(self.get(picture).expect("it is there"), from, tint, ctx);
            self.tinted.insert(key.clone(), baked);
        }
        ctx.draw_image_with_html_canvas_element_and_dw_and_dh(&self.tinted[&key], x, y, w, h).ok();
    }
}

fn bake(bitmap: &ImageBitmap, from: Rect, tint: Tint, on: &Context) -> HtmlCanvasElement {
    let canvas = another(&on.canvas().expect("it draws on a canvas"));
    let (w, h) = (from.width().round().max(1.), from.height().round().max(1.));
    canvas.set_width(w as u32);
    canvas.set_height(h as u32);
    let ctx = context(&canvas);
    ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        bitmap,
        from.x0,
        from.y0,
        from.width(),
        from.height(),
        0.,
        0.,
        w,
        h,
    )
    .ok();
    let mut pixels = ctx.get_image_data(0., 0., w, h).expect("the picture is ours").data();
    recolour(&mut pixels, tint);
    let picture = ImageData::new_with_u8_clamped_array(Clamped(&pixels), w as u32).expect("as many pixels as before");
    ctx.put_image_data(&picture, 0., 0.).ok();
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_did_not_arrive_is_asked_for_again() {
        let mut pictures = Pictures::default();
        pictures.ask("goose".into());
        pictures.ask("goose".into());
        assert_eq!(pictures.wanted(), ["goose"]);
        pictures.missed("goose");
        pictures.ask("goose".into());
        assert_eq!(pictures.wanted(), ["goose"]);
    }
}
