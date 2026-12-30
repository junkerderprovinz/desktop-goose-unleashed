use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use goose_core::kurbo::Size;
use goose_core::{Face, Font, Typesetter};
use js_sys::{Array, Intl, Object, Reflect};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::lines;
use crate::paper::{Context, context};

// She says something new every few seconds, so only so many texts are kept.
const KEPT: usize = 200;

/// The lines of a text and where they go.
pub struct Layout {
    pub lines: Vec<Line>,
    pub size: Size,
    /// From the top of a line down to where its letters stand.
    pub stand: f64,
}

pub struct Line {
    pub text: String,
    pub width: f64,
    pub from_the_right: bool,
}

#[derive(PartialEq, Eq, Hash)]
struct Key {
    text: String,
    face: Face,
    weight: u16,
    numbers: [u64; 3],
    balance: bool,
}

/// Breaks texts into lines, for whoever measures them and whoever draws them.
#[derive(Clone)]
pub struct Letters(Rc<RefCell<Desk>>);

struct Desk {
    ctx: Context,
    words: Intl::Segmenter,
    known: HashMap<Key, Rc<Layout>>,
}

impl Letters {
    pub fn new(page: &HtmlCanvasElement) -> Self {
        let options = Object::new();
        Reflect::set(&options, &"granularity".into(), &"word".into()).expect("a plain object");
        let words = Intl::Segmenter::new(&Array::new(), &options);
        Self(Rc::new(RefCell::new(Desk { ctx: context(&another(page)), words, known: HashMap::new() })))
    }

    pub fn layout(&self, text: &str, font: Font, width: f64, balance: bool) -> Rc<Layout> {
        let numbers = [font.size, font.lead, width].map(f64::to_bits);
        let key = Key { text: text.into(), face: font.face, weight: font.weight, numbers, balance };
        let mut desk = self.0.borrow_mut();
        if let Some(layout) = desk.known.get(&key) {
            return layout.clone();
        }
        if desk.known.len() == KEPT {
            desk.known.clear();
        }
        let layout = Rc::new(desk.lay(text, font, width, balance));
        desk.known.insert(key, layout.clone());
        layout
    }

    /// Letters that came in late are wider or narrower than the ones that stood in for them.
    pub fn measure_anew(&self) {
        self.0.borrow_mut().known.clear();
    }
}

impl Typesetter for Letters {
    fn measure(&mut self, text: &str, font: Font, width: f64, balance: bool) -> Size {
        self.layout(text, font, width, balance).size
    }
}

impl Desk {
    fn lay(&self, text: &str, font: Font, width: f64, balance: bool) -> Layout {
        self.ctx.set_font(&css_font(font));
        let mut measure = |text: &str| self.ctx.measure_text(text).map_or(0., |m| m.width());
        let mut lines = vec![];
        for paragraph in text.split('\n') {
            let from_the_right = lines::from_the_right(paragraph);
            let pieces = lines::pieces(paragraph, &mut |chunk| self.words(chunk));
            let break_up = if balance { lines::balance } else { lines::fill };
            lines.extend(break_up(&pieces, width, &mut measure).into_iter().map(|text| Line {
                width: measure(&text),
                text,
                from_the_right,
            }));
        }
        let tall = font.size * font.lead;
        let (above, below) = self.ctx.measure_text("x").map_or((0., 0.), |m| (m.font_bounding_box_ascent(), m.font_bounding_box_descent()));
        let widest = lines.iter().map(|l| l.width).fold(0., f64::max);
        Layout { size: Size::new(widest, tall * lines.len() as f64), stand: (tall + above - below) / 2., lines }
    }

    fn words(&self, chunk: &str) -> Vec<(usize, bool)> {
        let word = |data: JsValue| {
            let data: Intl::SegmentData = data.unchecked_into();
            (String::from(data.segment()).len(), data.is_word_like() == Some(true))
        };
        Array::from(&self.words.segment(chunk)).iter().map(word).collect()
    }
}

/// A canvas nobody sees.
pub fn another(page: &HtmlCanvasElement) -> HtmlCanvasElement {
    let document = page.owner_document().expect("the canvas is on a page");
    document.create_element("canvas").expect("a page can make a canvas").unchecked_into()
}

pub fn css_font(font: Font) -> String {
    let family = match font.face {
        Face::Sans => r#""IBM Plex Sans Variable", system-ui, sans-serif"#,
        Face::Hand => r#""Segoe Print", "Bradley Hand", "Comic Neue", cursive"#,
        Face::Serif => r#"Georgia, "Times New Roman", serif"#,
        Face::Mono => r#""Courier New", monospace"#,
        Face::Spray => r#""Sedgwick Ave Display", Impact, sans-serif"#,
        Face::Eerie => r#""Chiller", "Creepster", "Papyrus", cursive"#,
    };
    format!("{} {}px {family}", font.weight, font.size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_is_named_the_way_css_wants_it() {
        let font = Font::new(Face::Serif, 14.5, 800, 1.2);
        assert_eq!(css_font(font), r#"800 14.5px Georgia, "Times New Roman", serif"#);
    }
}
