//! What goes back and forth between the goose and the shell around her.

use std::collections::HashMap;

use kurbo::{Point, Rect, Size, Vec2};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::settings::{Mode, Settings};

/// The local time, as the shell reads it off the system.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// Milliseconds since 1970.
    pub unix: f64,
    /// The same for the last midnight.
    pub midnight: f64,
    /// Minutes since midnight.
    pub minute: u32,
    /// 0 is Sunday.
    pub weekday: u32,
    pub month: u32,
    pub day: u32,
    /// How many milliseconds ago somebody last typed or moved the pointer, where the system tells.
    pub idle: Option<f64>,
}

/// What the pointer looks like. In the browser she steals a drawing of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Arrow,
    Hand,
    Beam,
}

/// The cursor over one of her boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Arrow,
    Hand,
    Grab,
    Grabbing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowInFront {
    pub id: u64,
    pub place: Rect,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MenuAct {
    /// Only from the tray, where a click on her does the same.
    Ask,
    Meme,
    Note,
    Stick,
    Tidy,
    Crumbs,
    Laser,
    Ball,
    Cage,
    Quiet,
    Normal,
    Steroids,
    Sound,
    Settings,
    Quit,
}

impl MenuAct {
    /// The mode it switches to.
    pub fn mode(self) -> Option<Mode> {
        match self {
            Self::Quiet => Some(Mode::Quiet),
            Self::Normal => Some(Mode::Normal),
            Self::Steroids => Some(Mode::Steroids),
            _ => None,
        }
    }
}

/// What somebody did in the panel, as `ui/Panel.vue` sends it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "act", rename_all = "lowercase")]
pub enum PanelAct {
    Send(Wish),
    Password {
        text: String,
    },
    Allow,
    Deny,
    Trust,
    Stop,
    New,
    /// Goes on with a talk from the history, of which these are all the rounds.
    Resume {
        talk: f64,
        rounds: Vec<Exchange>,
    },
    /// The letter was read, and `note` goes back to whoever wrote it.
    Read {
        note: String,
    },
    /// There is something in the field for that note or for an answer to her, or it is empty again.
    Writes {
        on: bool,
    },
    Link {
        url: String,
    },
    Close,
}

/// Something she is told, with everything that goes along.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Wish {
    pub text: String,
    /// The message it answers.
    pub about: Option<Quote>,
    pub pictures: Vec<Shot>,
    pub files: Vec<Parcel>,
}

/// A message from the history that somebody answers.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Quote {
    /// Whoever wrote the letter. What was said in a talk has nobody here.
    pub from: Option<String>,
    /// Whether the user said it.
    pub own: bool,
    pub text: String,
}

/// A picture that goes along with a task. Both sizes are data URLs.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Shot {
    /// For the brain.
    pub url: String,
    /// For the panel and its history.
    pub small: String,
}

/// A picture her brain made.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct Made {
    /// Its name in the work folder.
    pub file: String,
    /// A small one as a data URL. The history goes without it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
}

/// Any other file that goes along with a task.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Parcel {
    pub name: String,
    /// What the browser takes it for, such as `application/pdf`, or nothing.
    pub kind: String,
    /// The contents in base64.
    pub data: String,
}

/// A task with its answer or a letter with the note that went back, as the history of the panel keeps it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Exchange {
    /// Milliseconds since 1970.
    pub at: f64,
    /// What all rounds of a talk have in common, which is the time it began. A letter has nothing here.
    pub talk: Option<f64>,
    /// Whoever wrote the letter. A task has nobody here.
    pub from: Option<String>,
    /// The message the task answers.
    pub about: Option<Quote>,
    /// The task, or the title of the letter.
    pub prompt: String,
    pub pictures: Vec<String>,
    /// The names of the files that went along.
    pub files: Vec<String>,
    pub answer: String,
    pub made: Vec<Made>,
    pub failed: bool,
    pub note: String,
}

/// A question and its answer, as a brain is told about them.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Round {
    pub prompt: String,
    /// The names of the files that went along.
    pub files: Vec<String>,
    pub answer: String,
}

/// What the panel shows, as `ui/Panel.vue` reads it.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PanelView {
    /// lock, ask, work, done or letter.
    pub phase: &'static str,
    pub name: String,
    /// The number of the talk, once it has begun.
    pub talk: Option<f64>,
    /// What was said before this task.
    pub earlier: Vec<Exchange>,
    pub about: Option<Quote>,
    pub prompt: String,
    pub pictures: Vec<String>,
    pub files: Vec<String>,
    /// What was written while she works, which comes right after it.
    pub next: Option<Exchange>,
    pub log: Vec<Entry>,
    /// What is being written right now.
    pub draft: String,
    pub thoughts: String,
    pub confirm: Option<Question>,
    pub result: String,
    pub failed: bool,
    pub demo: bool,
    pub wrong_password: bool,
    pub letter: Option<LetterView>,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct LetterView {
    pub from: String,
    pub title: String,
    pub text: String,
    /// open, sending or failed.
    pub state: &'static str,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Entry {
    Step {
        label: String,
        /// run, wait, ok or skip.
        status: &'static str,
        unasked: bool,
        #[serde(skip)]
        id: String,
    },
    Say {
        text: String,
    },
    Picture(Made),
    /// What the user said to a question instead of a yes or no.
    Told {
        text: String,
    },
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Question {
    pub label: String,
    pub path: Option<String>,
    pub detail: Option<String>,
    /// What to know before a yes.
    pub note: Option<String>,
}

/// News from the brain at work, in the words of the socket: `event` and `args`.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(tag = "event", content = "args", rename_all = "camelCase")]
pub enum Brain {
    Step(String, Value),
    StepDone(String, StepEnd),
    Say(#[serde(deserialize_with = "only")] String),
    /// The next piece of a text that comes as a whole with `Say` or `Done`.
    Write(#[serde(deserialize_with = "only")] String),
    /// The next piece of what it thinks on the way.
    Think(#[serde(deserialize_with = "only")] String),
    Picture(#[serde(deserialize_with = "only")] Made),
    /// Wants an [`Effect::Answer`] with the same id.
    Confirm(String, Value),
    /// `text`, or a `problem` with whatever its sentence needs.
    Done(#[serde(deserialize_with = "only")] Value),
    /// The server wants a password first.
    Locked,
}

// The arguments are always a list, also when there is only one.
fn only<'de, D: Deserializer<'de>, T: Deserialize<'de>>(from: D) -> Result<T, D::Error> {
    <[T; 1]>::deserialize(from).map(|[one]| one)
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct StepEnd {
    pub failed: bool,
    pub unasked: bool,
}

/// An appointment, as `agenda` returns it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Event {
    /// The connection it comes from in the settings.
    pub calendar: Value,
    pub id: String,
    pub title: String,
    pub start: f64,
    pub end: f64,
    pub all_day: bool,
}

/// A feed she follows, as `news` returns it.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Feed {
    /// The connection it belongs to in the settings.
    pub id: Value,
    pub source: String,
    /// The newest first.
    pub notices: Vec<Notice>,
    /// How many seconds the feed wants to be left alone, or 0 if it does not say.
    pub again: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Notice {
    pub id: String,
    pub title: String,
    pub link: Option<String>,
    pub letter: Option<Letter>,
}

/// What an entry has to say beyond its title, from somebody who waits for a word back.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Letter {
    /// Blank lines part the paragraphs, and one that starts with `# ` is a heading.
    pub text: String,
    /// Where the word goes.
    pub reply: String,
}

/// Notes and memes, as `ideas` returns them.
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Ideas {
    pub notes: Vec<String>,
    /// Each the name of a picture, the line above it and the line below.
    pub memes: Vec<Vec<String>>,
}

/// A place in the tune the band plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// Beats since the first one, with the way to the next as a fraction.
    pub beat: f64,
    pub second: f64,
}

impl Beat {
    /// No band keeps an even tempo, so every tune comes with the second each of its beats falls on.
    /// Before the first beat and after the last there is none.
    pub fn at(second: f64, beats: &[f64]) -> Option<Self> {
        let next = beats.iter().position(|b| *b > second).filter(|next| *next > 0)?;
        let last = beats[next - 1];
        Some(Self { beat: (next - 1) as f64 + (second - last) / (beats[next] - last), second })
    }
}

pub enum Input {
    Resize(Size),
    Settings(Box<Settings>),
    /// All the texts of a language, one of the files in `src/words/`.
    Words(String),
    /// At least once a second.
    Clock(Moment),
    /// The pointer moved, wherever on the screen that was.
    Pointer(Point, Look),
    /// The left button or a finger went down on one of the boxes of [`Goose::reach`](crate::Goose::reach),
    /// or anywhere at all while [`Goose::robbed`](crate::Goose::robbed) says so.
    Press(Point),
    Release(Point),
    /// The right button on the same boxes.
    RightClick(Point),
    /// Something was picked from the menu.
    Menu(MenuAct),
    Escape,
    /// The size the panel takes on the screen, whenever that changes.
    PanelSize(Size),
    Panel(PanelAct),
    /// News of the task with this number, see [`Effect::Task`].
    Brain(u32, Brain),
    /// The answer to [`Effect::AskFront`].
    Front(Option<WindowInFront>),
    /// The answer to [`Effect::AskScreenshot`]: whether [`Picture::Screen`](crate::Picture::Screen) can be drawn.
    Screenshot(bool),
    /// A film or a game fills the screen, or stopped doing so.
    FullScreen(bool),
    /// Whether the system asks for less motion.
    Calm(bool),
    /// Whether the system prefers dark windows.
    Dark(bool),
    /// How large the memes of the current helper are that the user brought along.
    Memes(Vec<Size>),
    /// The answer to [`Effect::Agenda`], with the ids of the calendars that could not be read.
    Agenda {
        events: Vec<Event>,
        unread: Vec<Value>,
    },
    /// The answer to [`Effect::Feeds`], without the feeds that could not be read.
    Feeds(Vec<Feed>),
    /// The answer to the [`Effect::Reply`] with this number: whether it arrived.
    Replied(u32, bool),
    /// The answer to [`Effect::Ideas`]. Without one she asks again later.
    Ideas(Ideas),
    /// How far the band has come, on every frame it plays.
    Band(Option<Beat>),
    /// Only the time, for a page that leaves the reminders and the news to another one.
    Time(Moment),
    /// What another page has kept since this one was opened, by the keys of [`Effect::Keep`].
    Memory(HashMap<String, String>),
    /// The password is missing, so the calendars, the feeds or the brain cannot be read.
    Locked,
    /// The settings window wants to see something: `honk`, `remind` or `prank:` and a name.
    Poke(String),
    /// A new version waits for a restart.
    Molted,
    /// There is a newer version she cannot fetch herself, and the address where it can be had.
    Newer {
        version: String,
        page: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Sound(Cue),
    /// Values to write over those in the settings, which come back as [`Input::Settings`].
    Change(Value),
    /// Shows the menu at this point with these entries.
    Menu {
        at: Point,
        name: String,
        acts: Vec<MenuAct>,
    },
    /// Closes the menu if it is open.
    NoMenu,
    /// Shows the panel, or nothing. Its place comes from [`Goose::panel`](crate::Goose::panel).
    Panel(Option<Box<PanelView>>),
    OpenSettings,
    Quit,
    /// Restarts into the new version.
    Restart,
    /// Holds the real pointer there.
    SetPointer(Point),
    AskFront,
    MoveWindow {
        id: u64,
        x: f64,
    },
    AskScreenshot,
    /// Things around her that a shell can move float up and come down somewhere else.
    Haunt,
    /// She is out of sight now, or back, because of a film or a game.
    StepAside(bool),
    /// Read the calendars between two times.
    Agenda {
        from: f64,
        to: f64,
    },
    /// Read these of the feeds in the settings.
    Feeds(Vec<Value>),
    /// Sends word that a letter from this feed was read.
    Reply {
        /// Comes back in [`Input::Replied`].
        id: u32,
        feed: Value,
        to: String,
        note: String,
    },
    /// Have the brain make up some more like these.
    Ideas(Ideas),
    /// Opens a page in the browser.
    OpenLink(String),
    /// Keeps a note for the next start, where it comes back in [`Start::memory`].
    Keep {
        key: &'static str,
        value: String,
    },
    Password(String),
    Task {
        /// Comes back in [`Input::Brain`]. What an earlier task still has to say is of no interest.
        id: u32,
        prompt: String,
        pictures: Vec<String>,
        /// The talk it belongs to, from its beginning.
        before: Vec<Round>,
        files: Vec<Parcel>,
    },
    /// Adds this to the history of the panel, which the shell keeps and the panel reads from there.
    Remember(Exchange),
    Answer {
        id: String,
        ok: bool,
        /// What the user wants in place of the step they said no to.
        instead: Option<String>,
    },
    StopTask,
}

/// Something for the speakers.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    /// 0 to 1, whenever the setting changes or she has to be silent.
    Volume(f64),
    Clip {
        name: String,
        level: f64,
    },
    /// Keeps a clip going at this level, and lets it die away over about `ease` seconds at 0.
    Loop {
        name: &'static str,
        level: f64,
        ease: f64,
    },
    /// Her own voice, or one of the honks the user gave her.
    Honk {
        pitch: f64,
    },
    /// Two seconds of the loudest honk there is.
    Bellow,
    Peep,
    Thump {
        level: f64,
    },
    Splash,
    Band {
        tune: &'static str,
        from: f64,
    },
    /// The band stops over about `ease` seconds.
    Silence {
        ease: f64,
    },
}

/// The place of the panel, and the outline of its bubble in its own coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub at: Point,
    pub outline: String,
    /// The corner to pull it larger by: how far that one goes for each pixel the bubble grows, and in which direction.
    pub grip: Vec2,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beat_follows_the_band() {
        let beats = [1., 2., 4.];
        assert_eq!(Beat::at(3., &beats).map(|b| b.beat), Some(1.5));
        assert_eq!((Beat::at(0.5, &beats), Beat::at(4., &beats)), (None, None));
    }

    #[test]
    fn news_come_in_the_words_of_the_socket() {
        let read = |text| serde_json::from_str::<Brain>(text).unwrap();
        assert_eq!(read(r#"{"event":"say","args":["Hello"]}"#), Brain::Say("Hello".into()));
        assert_eq!(read(r#"{"event":"write","args":["Hel"]}"#), Brain::Write("Hel".into()));
        assert_eq!(read(r#"{"event":"think","args":["Hm"]}"#), Brain::Think("Hm".into()));
        let done = read(r#"{"event":"stepDone","args":["7",{"failed":true}]}"#);
        assert_eq!(done, Brain::StepDone("7".into(), StepEnd { failed: true, unasked: false }));
        let text = read(r#"{"event":"done","args":[{"text":"There."}]}"#);
        assert_eq!(text, Brain::Done(serde_json::json!({ "text": "There." })));
    }
}
