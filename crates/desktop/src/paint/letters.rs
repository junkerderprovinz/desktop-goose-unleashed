use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use goose_core::kurbo::Size;
use goose_core::peniko::Blob;
use goose_core::{Align, Block, Face, Font, Typesetter};
use parley::fontique::FontInfoOverride;
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontWeight, Language, Layout, LayoutContext, LineHeight, OverflowWrap,
    StyleProperty,
};

use crate::files::Files;

const PLEX: &str = "IBM Plex Sans Variable";
const SPRAY: &str = "Sedgwick Ave Display";
/// The alphabets the settings window brings the typeface for. All others fall back to the system.
const ALPHABETS: [&str; 6] = ["latin", "latin-ext", "cyrillic", "cyrillic-ext", "greek", "vietnamese"];
/// More layouts than ever lie on the screen at once.
const KEPT: usize = 200;

fn family(face: Face) -> &'static str {
    match face {
        Face::Sans => r#""IBM Plex Sans Variable", system-ui, sans-serif"#,
        Face::Hand => r#""Segoe Print", "Bradley Hand", "Comic Neue", cursive"#,
        Face::Serif => r#"Georgia, "Times New Roman", serif"#,
        Face::Mono => "ui-monospace, Consolas, monospace",
        Face::Spray => r#""Sedgwick Ave Display", Impact, sans-serif"#,
        Face::Eerie => "Chiller, Creepster, Papyrus, cursive",
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    text: String,
    face: Face,
    weight: u16,
    /// Size, line height and width, bit by bit.
    numbers: [u64; 3],
    align: Align,
    balance: bool,
}

struct Case {
    fonts: FontContext,
    context: LayoutContext<()>,
    language: Option<Language>,
    layouts: HashMap<Key, Rc<Layout<()>>>,
}

/// Sets text into lines. The goose measures with the same layouts the painter draws.
#[derive(Clone)]
pub struct Letters(Rc<RefCell<Case>>);

impl Letters {
    pub fn new(files: &Files) -> Self {
        let mut fonts = FontContext::new();
        let mut add = |file: &str, name| {
            let Some(font) = files(file).and_then(|bytes| wuff::decompress_woff2(&bytes).ok()) else { return };
            let known_as = FontInfoOverride { family_name: Some(name), ..Default::default() };
            fonts.collection.register_fonts(Blob::from(font), Some(known_as));
        };
        for alphabet in ALPHABETS {
            add(&format!("settings/ibm-plex-sans-{alphabet}-wght-normal.woff2"), PLEX);
        }
        add("fonts/sedgwick-ave-display.woff2", SPRAY);
        Self(Rc::new(RefCell::new(Case { fonts, context: LayoutContext::new(), language: None, layouts: HashMap::new() })))
    }

    /// Chinese, Japanese and Korean share characters that each of them writes differently.
    pub fn speak(&self, language: &str) {
        let mut case = self.0.borrow_mut();
        case.language = Language::parse(language).ok();
        case.layouts.clear();
    }

    pub fn layout(&self, block: &Block) -> Rc<Layout<()>> {
        self.0.borrow_mut().layout(&block.text, block.font, block.size.width, block.align, block.balance)
    }
}

impl Typesetter for Letters {
    fn measure(&mut self, text: &str, font: Font, width: f64, balance: bool) -> Size {
        let layout = self.0.borrow_mut().layout(text, font, width, Align::Start, balance);
        // Rounded up, because a line that gets exactly its own width might break once more.
        Size::new(f64::from(layout.width()).ceil(), layout.height().into())
    }
}

impl Case {
    fn layout(&mut self, text: &str, font: Font, width: f64, align: Align, balance: bool) -> Rc<Layout<()>> {
        let numbers = [font.size, font.lead, width].map(f64::to_bits);
        let key = Key { text: text.into(), face: font.face, weight: font.weight, numbers, align, balance };
        if let Some(layout) = self.layouts.get(&key) {
            return layout.clone();
        }
        let mut builder = self.context.ranged_builder(&mut self.fonts, text, 1., false);
        builder.push_default(FontFamily::Source(family(font.face).into()));
        builder.push_default(StyleProperty::FontSize(font.size as f32));
        builder.push_default(FontWeight::new(font.weight.into()));
        builder.push_default(LineHeight::FontSizeRelative(font.lead as f32));
        builder.push_default(StyleProperty::Locale(self.language));
        builder.push_default(OverflowWrap::BreakWord);
        let mut layout = builder.build(text);
        if align == Align::Middle {
            layout.set_alignment(Alignment::Center, AlignmentOptions::default());
        }
        let width = width as f32;
        layout.break_all_lines(Some(width));
        if balance && layout.len() > 1 {
            level(&mut layout, width, align);
        }
        let layout = Rc::new(layout);
        if self.layouts.len() >= KEPT {
            self.layouts.clear();
        }
        self.layouts.insert(key, layout.clone());
        layout
    }
}

/// Breaks the lines at the smallest width that needs no more of them and splits no word.
fn level(layout: &mut Layout<()>, width: f32, align: Align) {
    let lines = layout.len();
    let (mut tight, mut wide) = (layout.calculate_content_widths().min.min(width), width);
    while wide - tight > 0.5 {
        let middle = (tight + wide) / 2.;
        layout.break_all_lines(Some(middle));
        if layout.len() > lines {
            tight = middle;
        } else {
            wide = middle;
        }
    }
    let spare = width - wide;
    let left = match align {
        Align::Middle => spare / 2.,
        Align::Start if layout.is_rtl() => spare,
        Align::Start => 0.,
    };
    let mut breaker = layout.break_lines();
    let state = breaker.state_mut();
    state.set_layout_max_advance(width);
    state.set_line_max_advance(wide);
    state.set_line_x(left);
    while breaker.break_next().is_some() {}
    breaker.finish();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::on_disk;

    const LINE: &str = "The goose has taken your pointer and will not give it back before dinner.";
    const BUBBLE: Font = Font::new(Face::Sans, 17., 700, 1.3);
    const HAND: Font = Font::new(Face::Hand, 22., 400, 1.3);

    fn widths(layout: &Layout<()>) -> Vec<f32> {
        layout.lines().map(|line| line.metrics().advance - line.metrics().hanging_advance).collect()
    }

    #[test]
    fn balanced_lines_are_about_as_long_as_each_other() {
        let mut letters = Letters::new(&on_disk());
        let size = letters.measure(LINE, BUBBLE, 280., true);
        let greedy = letters.measure(LINE, BUBBLE, 280., false);
        assert_eq!(size.height, greedy.height);
        assert!(size.width < greedy.width);
        let block = Block { text: LINE.into(), font: BUBBLE, align: Align::Middle, balance: true, size };
        let layout = letters.layout(&block);
        assert_eq!(f64::from(layout.height()), size.height);
        let widths = widths(&layout);
        let last = widths.last().unwrap();
        assert!(widths.iter().all(|w| w - last < 90.), "{widths:?}");
    }

    #[test]
    fn a_block_keeps_its_middle_when_it_is_wider_than_its_text() {
        let letters = Letters::new(&on_disk());
        let size = Size::new(300., 60.);
        let block = Block { text: LINE.into(), font: BUBBLE, align: Align::Middle, balance: true, size };
        for line in letters.layout(&block).lines() {
            let metrics = line.metrics();
            let middle = metrics.inline_min_coord + metrics.offset + (metrics.advance - metrics.hanging_advance) / 2.;
            assert!((middle - 150.).abs() < 3., "{middle}");
        }
    }

    #[test]
    fn a_mark_in_front_has_a_line_run_from_the_right_and_takes_no_room() {
        let letters = Letters::new(&on_disk());
        let set = |text: &str| {
            let size = letters.clone().measure(text, BUBBLE, 280., false);
            letters.layout(&Block { text: text.into(), font: BUBBLE, align: Align::Middle, balance: false, size })
        };
        let (plain, marked) = (set("Booh שולט פה."), set("\u{200f}Booh שולט פה."));
        assert!(!plain.is_rtl() && marked.is_rtl());
        assert!((plain.width() - marked.width()).abs() < 1., "{} {}", plain.width(), marked.width());
    }

    #[test]
    fn the_line_height_is_a_multiple_of_the_size() {
        let mut letters = Letters::new(&on_disk());
        assert_eq!(letters.measure("Honk", BUBBLE, 280., false).height.round(), 22.);
    }

    #[test]
    fn thai_breaks_between_words_without_a_space() {
        let note = "ตำนานว่าฝูงห่านร้องลั่นจนช่วยกรุงโรมไว้";
        assert!(Letters::new(&on_disk()).measure(note, HAND, 214., false).width <= 214.);
    }

    #[test]
    fn a_word_too_long_for_a_line_goes_on_in_the_next() {
        let mut letters = Letters::new(&on_disk());
        for balance in [false, true] {
            let size = letters.measure("Hooooooooooooooooooooooooonk", BUBBLE, 100., balance);
            assert!(size.width <= 100. && size.height > 2. * 22., "{size:?}");
        }
    }

    #[test]
    fn balancing_splits_no_word_that_fits_on_a_line() {
        let text = "Geburtstagsvorbereitungen am See";
        let mut letters = Letters::new(&on_disk());
        let word = letters.measure("Geburtstagsvorbereitungen", BUBBLE, 280., false).width;
        assert!(letters.measure(text, BUBBLE, word + 5., true).width >= word);
    }
}
