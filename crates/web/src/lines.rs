//! Breaks text into lines.

use unicode_segmentation::UnicodeSegmentation;

// Widths come back from the browser with some noise in the last digits.
const SLACK: f64 = 0.01;

/// Text that stays on one line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece<'a> {
    text: &'a str,
    /// A space sets it apart from the one before.
    spaced: bool,
}

/// Cuts a paragraph where a line may end. `words` finds the words in a script that writes none
/// apart, each as its length in bytes and whether it is one rather than punctuation.
pub fn pieces<'a>(paragraph: &'a str, words: &mut dyn FnMut(&str) -> Vec<(usize, bool)>) -> Vec<Piece<'a>> {
    let mut all = vec![];
    for chunk in paragraph.split([' ', '\t']).filter(|c| !c.is_empty()) {
        let mut starts = if chunk.chars().any(unspaced) { word_starts(chunk, &words(chunk)) } else { hyphen_ends(chunk) };
        starts.push(chunk.len());
        let mut from = 0;
        for to in starts {
            all.push(Piece { text: &chunk[from..to], spaced: from == 0 && !all.is_empty() });
            from = to;
        }
    }
    all
}

fn unspaced(c: char) -> bool {
    matches!(c,
        '\u{e00}'..='\u{eff}' // Thai and Lao
        | '\u{1000}'..='\u{109f}' // Burmese
        | '\u{1780}'..='\u{17ff}' // Khmer
        | '\u{3040}'..='\u{30ff}' // Japanese syllables
        | '\u{3400}'..='\u{9fff}' // Chinese characters
        | '\u{f900}'..='\u{faff}')
}

// Punctuation stays with the word before it, and an opening bracket with the one after.
fn word_starts(chunk: &str, words: &[(usize, bool)]) -> Vec<usize> {
    let mut starts = vec![];
    let mut at = 0;
    let mut opened = true;
    for &(length, is_word) in words {
        let opens = chunk[at..at + length].chars().all(|c| "([{「『（【《〈“‘".contains(c));
        if (is_word || opens) && !opened {
            starts.push(at);
        }
        opened = opens;
        at += length;
    }
    starts
}

fn hyphen_ends(chunk: &str) -> Vec<usize> {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    let between = |at: usize| letter(chunk[..at].chars().next_back()) && letter(chunk[at + 1..].chars().next());
    chunk.match_indices('-').filter(|(at, _)| between(*at)).map(|(at, _)| at + 1).collect()
}

/// Fills one line after the other. A word is only broken when it has no room on a line of its own.
pub fn fill(pieces: &[Piece], width: f64, measure: &mut dyn FnMut(&str) -> f64) -> Vec<String> {
    let mut lines = vec![];
    let mut line = String::new();
    for piece in pieces {
        let longer = format!("{line}{}{}", if piece.spaced && !line.is_empty() { " " } else { "" }, piece.text);
        if measure(&longer) <= width + SLACK {
            line = longer;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        if measure(piece.text) <= width + SLACK {
            line = piece.text.into();
            continue;
        }
        for letter in piece.text.graphemes(true) {
            if !line.is_empty() && measure(&format!("{line}{letter}")) > width + SLACK {
                lines.push(std::mem::take(&mut line));
            }
            line += letter;
        }
    }
    lines.push(line);
    lines
}

/// As many lines as [`fill`] needs, but of about the same length.
pub fn balance(pieces: &[Piece], width: f64, measure: &mut dyn FnMut(&str) -> f64) -> Vec<String> {
    let lines = fill(pieces, width, measure);
    let mut narrow = pieces.iter().map(|p| measure(p.text)).fold(0., f64::max);
    if lines.len() == 1 || narrow >= width {
        return lines;
    }
    let mut wide = width;
    while wide - narrow > 0.5 {
        let middle = f64::midpoint(narrow, wide);
        if fill(pieces, middle, measure).len() > lines.len() {
            narrow = middle;
        } else {
            wide = middle;
        }
    }
    fill(pieces, wide, measure)
}

/// Whether the first letter of the text belongs to a script that starts on the right, or a mark in front says so.
pub fn from_the_right(text: &str) -> bool {
    const MARK: char = '\u{200f}';
    let first = text.chars().find(|c| c.is_alphabetic() || *c == MARK);
    first.is_some_and(|c| matches!(c, MARK | '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(text: &str) -> f64 {
        text.graphemes(true).count() as f64
    }

    // Stands in for the dictionary of the browser with words of two letters.
    fn pairs(chunk: &str) -> Vec<(usize, bool)> {
        let letters: Vec<&str> = chunk.graphemes(true).collect();
        let is_word = |s: &str| s.chars().all(char::is_alphanumeric);
        letters
            .chunk_by(|a, b| is_word(a) && is_word(b))
            .flat_map(|run| run.chunks(2))
            .map(|w| (w.concat().len(), is_word(&w.concat())))
            .collect()
    }

    fn filled(text: &str, width: f64) -> Vec<String> {
        fill(&pieces(text, &mut pairs), width, &mut letters)
    }

    fn balanced(text: &str, width: f64) -> Vec<String> {
        balance(&pieces(text, &mut pairs), width, &mut letters)
    }

    #[test]
    fn a_line_ends_between_words() {
        assert_eq!(filled("I  have your keys", 10.), ["I have", "your keys"]);
        assert_eq!(filled("", 10.), [""]);
    }

    #[test]
    fn a_line_may_end_after_a_hyphen_between_letters() {
        assert_eq!(filled("a bread-shaped hole", 9.), ["a bread-", "shaped", "hole"]);
        assert_eq!(filled("it is -10 out", 8.), ["it is", "-10 out"]);
    }

    #[test]
    fn a_space_that_does_not_break_holds_the_line_together() {
        assert_eq!(filled("Du pain\u{a0}!", 7.), ["Du", "pain\u{a0}!"]);
    }

    #[test]
    fn a_word_too_long_for_a_line_is_broken() {
        assert_eq!(filled("so Hooonk", 4.), ["so", "Hooo", "nk"]);
    }

    #[test]
    fn scripts_without_spaces_break_between_words() {
        assert_eq!(filled("散歩時間、開始「休憩」", 5.), ["散歩時間、", "開始", "「休憩」"]);
        assert_eq!(filled("ไปเดิน", 3.), ["ไป", "เดิน"]);
    }

    #[test]
    fn balanced_lines_have_about_the_same_length() {
        assert_eq!(filled("this is my pond now ok", 19.), ["this is my pond now", "ok"]);
        assert_eq!(balanced("this is my pond now ok", 19.), ["this is my", "pond now ok"]);
        assert_eq!(balanced("Hooooooonk hi", 11.), ["Hooooooonk", "hi"]);
    }

    #[test]
    fn a_text_breaks_the_same_way_in_the_width_it_was_measured_to_take() {
        let text = "the bread is a lie and so is the pond behind the house";
        for width in 6..40 {
            for lay in [filled, balanced] {
                let lines = lay(text, f64::from(width));
                let tight = lines.iter().map(|l| letters(l)).fold(0., f64::max);
                assert_eq!(lay(text, tight), lines, "{width}");
            }
        }
    }

    #[test]
    fn the_first_letter_tells_where_a_line_starts() {
        assert!(from_the_right("«שלום» Honk"));
        assert!(from_the_right("12 خبز"));
        assert!(from_the_right("\u{200f}Honk"));
        assert!(!from_the_right("Honk خبز") && !from_the_right("?!"));
    }
}
