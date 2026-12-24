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

    pub fn text(&self, name: &str) -> String {
        let texts: Value = serde_json::from_str(self.texts).expect("every language is an object");
        texts[name].as_str().unwrap_or_default().into()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_language_has_a_title_for_the_settings() {
        for (language, texts) in LANGUAGES {
            assert!(!Words { language, texts }.text("settings").is_empty(), "{language}");
        }
    }

    #[test]
    fn the_picked_language_wins_and_english_stands_in() {
        let of = |language: &str| Words::of(&json!({ "language": language })).language;
        assert_eq!([of("de"), of("nb-NO"), of("tlh")], ["de", "no", "en"]);
    }
}
