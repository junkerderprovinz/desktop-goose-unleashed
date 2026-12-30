use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Helper {
    Goose,
    Booh,
    Raccoon,
}

impl Helper {
    pub const ALL: [Self; 3] = [Self::Goose, Self::Booh, Self::Raccoon];

    /// What the settings and the files call it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Goose => "goose",
            Self::Booh => "booh",
            Self::Raccoon => "raccoon",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Quiet,
    #[default]
    Normal,
    Steroids,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Rate {
    Rare,
    #[default]
    Normal,
    Often,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// The settings she goes by. The settings window keeps more in the same object, which stays its own business.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub helper: Option<Helper>,
    pub names: HashMap<String, String>,
    pub mode: Mode,
    pub rate: Rate,
    /// Whatever is missing here is allowed, except in quiet mode.
    pub pranks: HashMap<String, bool>,
    /// The pranks as they were before quiet mode, which come back with the noise.
    pub loud: Option<HashMap<String, bool>>,
    pub sound: bool,
    pub volume: f64,
    /// What a finished task sounds like, one of the clips `done-…` or `none`.
    pub done_sound: String,
    pub night: bool,
    pub night_hours: [String; 2],
    pub brains: Vec<Value>,
    pub brain: Value,
    /// What makes her pictures, if she has something for that.
    pub painter: Option<Value>,
    pub ask: String,
    pub folder: String,
    pub tools: Vec<Value>,
    /// Whether her brain may see and use the windows on the desktop.
    pub sight: bool,
    pub calendars: Vec<Value>,
    pub feeds: Vec<Value>,
    pub lead: f64,
    pub stubborn: bool,
    pub digest: bool,
    pub digest_at: String,
    pub water: bool,
    pub breaks: bool,
    pub home: bool,
    pub home_at: String,
    pub accent: String,
    pub theme: Theme,
    pub fullscreen: bool,
    pub hats: HashMap<String, String>,
    pub special_days: bool,
    pub steps: bool,
    pub sleepy: bool,
    /// Whether her brain makes up notes and memes.
    pub ideas: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            helper: None,
            names: HashMap::new(),
            mode: Mode::Normal,
            rate: Rate::Normal,
            pranks: HashMap::new(),
            loud: None,
            sound: true,
            volume: 60.,
            done_sound: "kalimba".into(),
            night: true,
            night_hours: ["22:00".into(), "07:00".into()],
            brains: vec![json!({ "id": 1, "client": "claude-code", "command": "claude" })],
            brain: 1.into(),
            painter: None,
            ask: "always".into(),
            folder: "goose-work".into(),
            tools: vec![],
            sight: true,
            calendars: vec![],
            feeds: vec![],
            lead: 10.,
            stubborn: true,
            digest: false,
            digest_at: "08:00".into(),
            water: false,
            breaks: false,
            home: false,
            home_at: "17:30".into(),
            accent: String::new(),
            theme: Theme::System,
            fullscreen: true,
            hats: HashMap::new(),
            special_days: true,
            steps: true,
            sleepy: true,
            ideas: false,
        }
    }
}

impl Settings {
    pub(crate) fn allows(&self, prank: &str) -> bool {
        // The settings window switches on what an update brings, so in quiet mode a prank counts once it is among the loud ones.
        let known = self.loud.as_ref().is_none_or(|loud| loud.contains_key(prank));
        self.pranks.get(prank).map_or(!self.is_quiet(), |on| *on && (known || !self.is_quiet()))
    }

    pub(crate) fn is_quiet(&self) -> bool {
        self.mode == Mode::Quiet
    }

    /// What another mode changes in the settings, the same as `setMode` in `src/store.js`.
    pub(crate) fn with_mode(&self, mode: Mode) -> Value {
        if mode == Mode::Quiet {
            let off: HashMap<_, _> = self.pranks.keys().map(|prank| (prank, false)).collect();
            return json!({ "mode": mode, "pranks": off, "loud": self.pranks });
        }
        match &self.loud {
            Some(loud) if self.is_quiet() => json!({ "mode": mode, "pranks": loud, "loud": null }),
            _ => json!({ "mode": mode }),
        }
    }

    /// What a helper is called, by the user or by birth.
    pub fn name(&self, helper: Helper) -> &str {
        let known = match helper {
            Helper::Goose => "Lady Honk",
            Helper::Booh => "Sir Booh",
            Helper::Raccoon => "Lord Loot",
        };
        self.names.get(helper.id()).filter(|name| !name.is_empty()).map_or(known, String::as_str)
    }
}

/// How many minutes after midnight a time like 07:30 is.
pub(crate) fn minutes_of(time: &str) -> Option<u32> {
    let (hours, minutes) = time.split_once(':')?;
    Some(hours.parse::<u32>().ok()? * 60 + minutes.parse::<u32>().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_window_saved_before_is_understood() {
        let saved = r##"{"helper":"goose","mode":"steroids","pranks":{"egg":false},"nightHours":["23:00","06:00"],"accent":"#ff0000","oled":true,"loud":null}"##;
        let settings: Settings = serde_json::from_str(saved).unwrap();
        assert_eq!((settings.helper, settings.mode), (Some(Helper::Goose), Mode::Steroids));
        assert!(!settings.allows("egg") && settings.allows("peck"));
        assert_eq!(settings.night_hours[0], "23:00");
        assert_eq!(settings.name(Helper::Booh), "Sir Booh");
    }

    #[test]
    fn a_prank_that_is_new_to_the_settings_stays_off_in_quiet_mode() {
        let read = |saved: &str| -> Settings { serde_json::from_str(saved).unwrap() };
        assert!(read(r#"{"mode":"normal","pranks":{"ball":false}}"#).allows("safe"));
        assert!(!read(r#"{"mode":"quiet","pranks":{"ball":false}}"#).allows("safe"));
        let quiet = read(r#"{"mode":"quiet","pranks":{"ball":true,"egg":false,"safe":true},"loud":{"ball":true,"egg":true}}"#);
        assert!(quiet.allows("ball") && !quiet.allows("egg") && !quiet.allows("safe"));
    }

    #[test]
    fn another_mode_changes_the_same_as_in_the_settings_window() {
        let change = |saved: Value, mode| serde_json::from_value::<Settings>(saved).unwrap().with_mode(mode);
        let normal = json!({ "mode": "normal", "pranks": { "ball": true, "egg": false } });
        assert_eq!(
            change(normal.clone(), Mode::Quiet),
            json!({ "mode": "quiet", "pranks": { "ball": false, "egg": false }, "loud": { "ball": true, "egg": false } })
        );
        assert_eq!(change(normal, Mode::Steroids), json!({ "mode": "steroids" }));
        let quiet = json!({ "mode": "quiet", "pranks": { "ball": false, "egg": true }, "loud": { "ball": true, "egg": false } });
        assert_eq!(change(quiet, Mode::Normal), json!({ "mode": "normal", "pranks": { "ball": true, "egg": false }, "loud": null }));
        assert_eq!(change(json!({ "mode": "quiet", "pranks": { "ball": false } }), Mode::Normal), json!({ "mode": "normal" }));
    }

    #[test]
    fn a_time_is_minutes_after_midnight() {
        assert_eq!(minutes_of("07:30"), Some(450));
        assert_eq!(minutes_of(""), None);
    }
}
