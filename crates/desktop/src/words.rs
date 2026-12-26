use serde_json::Value;

macro_rules! languages {
    ($($code:literal)*) => {
        const LANGUAGES: &[(&str, &str)] = &[$(($code, include_str!(concat!("../../../src/words/", $code, ".json")))),*];
    };
}

languages! {
    "ar" "bg" "ca" "cs" "da" "de" "el" "en" "es" "et" "eu" "fa" "fi" "fr" "gl" "he" "hi" "hr" "hu" "id" "is" "it" "ja" "ko"
    "lt" "lv" "ms" "nl" "no" "pl" "pt" "ro" "ru" "sk" "sl" "sr" "sv" "th" "tr" "uk" "vi" "zh"
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words {
    pub language: &'static str,
    pub texts: &'static str,
}

impl Words {
    /// The language picked in the settings or else that of the system. English stands in for those without a translation.
    pub fn of(settings: &Value) -> Self {
        let picked = settings["language"].as_str().filter(|picked| *picked != "system").map(String::from);
        let wanted = picked.or_else(sys_locale::get_locale).unwrap_or_default().to_lowercase();
        let code = match wanted.split(['-', '_']).next() {
            // Systems name the two ways of writing Norwegian.
            Some("nb" | "nn") => "no",
            code => code.unwrap_or_default(),
        };
        let find = |code| LANGUAGES.iter().find(|(own, _)| *own == code);
        let (language, texts) = *find(code).or_else(|| find("en")).expect("English is always there");
        Self { language, texts }
    }

    /// The text with this name, which goes `outer/inner` for one in a group.
    pub fn text(&self, name: &str) -> String {
        let texts: Value = serde_json::from_str(self.texts).expect("every language is an object");
        texts.pointer(&format!("/{name}")).and_then(Value::as_str).unwrap_or_default().into()
    }

    #[cfg(test)]
    pub fn all() -> impl Iterator<Item = Self> {
        LANGUAGES.iter().map(|(language, texts)| Self { language, texts })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_language_has_a_title_for_the_settings() {
        for words in Words::all() {
            assert!(!words.text("settings").is_empty(), "{}", words.language);
        }
    }

    #[test]
    fn the_picked_language_wins_and_english_stands_in() {
        let of = |language: &str| Words::of(&json!({ "language": language })).language;
        assert_eq!([of("de"), of("nb-NO"), of("tlh")], ["de", "no", "en"]);
    }
}
