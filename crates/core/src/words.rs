use serde_json::Value;
use unicode_segmentation::UnicodeSegmentation;

/// Everything she can say in one language.
pub(crate) struct Words(Value);

impl Words {
    pub fn new(json: &str) -> serde_json::Result<Self> {
        serde_json::from_str(json).map(Self)
    }

    fn at(&self, path: &str) -> &Value {
        path.split('.').fold(&self.0, |at, key| &at[key])
    }

    pub fn known(&self, path: &str) -> bool {
        self.at(path).is_string()
    }

    pub fn has(&self, path: &str) -> bool {
        !self.at(path).is_null()
    }

    /// Whether the language is one like Hebrew, which any of its words can tell.
    pub fn run_leftward(&self) -> bool {
        self.at("later").as_str().and_then(|word| word.chars().next()).is_some_and(from_the_right)
    }

    /// The text at a path like `problem.noBrain`, with `{name}` filled in from `vars`.
    pub fn text(&self, path: &str, vars: &[(&str, &str)]) -> String {
        let mut text = self.at(path).as_str().unwrap_or_default().to_owned();
        for (name, value) in vars {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// The texts to pick from under a key, each with all its parts.
    pub fn lines(&self, key: &str) -> Vec<Vec<String>> {
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let row = |v: &Value| v.as_array().map_or_else(|| vec![text(v)], |parts| parts.iter().map(text).collect());
        self.at(key).as_array().map(|all| all.iter().map(row).collect()).unwrap_or_default()
    }
}

/// Whether the letter belongs to a script that starts on the right.
pub(crate) fn from_the_right(letter: char) -> bool {
    matches!(letter, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}

/// The letters of a word one by one. Scripts that join theirs fall apart that way, so such a word stays in one piece.
pub(crate) fn letters(word: &str) -> Vec<&str> {
    let joined = |c: char| matches!(c, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}' | '\u{8a0}'..='\u{8ff}' | '\u{900}'..='\u{97f}' | '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}');
    if word.chars().any(joined) { vec![word] } else { word.graphemes(true).collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_gets_its_blanks_filled_in() {
        let words = Words::new(r#"{"a": {"b": "In {min} minutes: {what}"}}"#).unwrap();
        assert_eq!(words.text("a.b", &[("min", "5"), ("what", "lunch")]), "In 5 minutes: lunch");
        assert!(!words.known("a.c"));
    }

    #[test]
    fn letters_that_join_stay_together() {
        assert_eq!(letters("BRÖT"), ["B", "R", "Ö", "T"]);
        assert_eq!(letters("خبز"), ["خبز"]);
    }

    #[test]
    fn a_line_that_starts_with_a_latin_word_still_runs_from_the_right_in_hebrew() {
        use crate::canvas::{Align, Face, Font};
        let goose = crate::goose::tests::goose(serde_json::json!({}));
        let set = |text: &str| goose.play.with(|w| w.block(text, Font::new(Face::Sans, 17., 700, 1.3), 280., Align::Middle).text);
        assert_eq!(set("Booh rules here."), "Booh rules here.");
        goose.play.with(|w| w.words = Words::new(include_str!("../../../src/words/he.json")).unwrap());
        assert_eq!(set("Booh שולט פה עכשיו."), "\u{200f}Booh שולט פה עכשיו.");
        assert_eq!(["שלום Booh", "Booh!", "12:30"].map(set), ["שלום Booh", "Booh!", "12:30"]);
    }

    #[test]
    fn every_language_says_as_much_as_english() {
        fn same(path: &str, en: &Value, other: &Value) {
            match (en, other) {
                (Value::Object(a), Value::Object(b)) => {
                    assert_eq!(a.keys().collect::<Vec<_>>(), b.keys().collect::<Vec<_>>(), "{path}");
                    a.iter().for_each(|(key, value)| same(&format!("{path}.{key}"), value, &b[key]));
                }
                (Value::Array(a), Value::Array(b)) => assert!(a.is_empty() == b.is_empty(), "{path}"),
                (Value::String(_), Value::String(_)) => {}
                _ => panic!("{path} is something else"),
            }
        }
        let read = |path| serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap()).unwrap();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/words");
        let en = read(folder.join("en.json"));
        let files: Vec<_> = std::fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()).collect();
        assert_eq!(files.len(), 42);
        for file in files {
            same(&file.file_stem().unwrap().to_string_lossy(), &en, &read(file.clone()));
        }
    }
}
