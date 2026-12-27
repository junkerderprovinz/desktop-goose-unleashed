//! Has a brain make up notes and memes.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::time::timeout;

use crate::errand::ponder;
use crate::host::Host;
use crate::problem::Problem;
use crate::settings::Brain;

const PATIENCE: Duration = Duration::from_secs(300);

/// What the pictures show, by the names the page knows them by.
const PICTURES: [(&str, &str); 22] = [
    ("honk", "the goose screams with her beak wide open"),
    ("idle", "the goose stands there and stares at you"),
    ("blink", "the goose has her eyes closed and looks innocent"),
    ("peck", "the goose pecks at the ground"),
    ("knife", "the goose holds a knife in her beak"),
    ("stick", "the goose has brought a big stick"),
    ("shades", "sunglasses slide onto the face of the goose"),
    ("inhale", "the goose takes a deep breath, then screams, and the line below only shows with the scream"),
    ("chart", "the goose presents a chart that goes up"),
    ("brain", "the goose has an idea"),
    ("tools", "the goose stands there with tools"),
    ("calendar", "the goose has a calendar in her beak"),
    ("ghost", "the ghost waves"),
    ("ghostIdle", "the ghost floats there"),
    ("ghostBrain", "the ghost has an idea"),
    ("ghostTools", "the ghost carries tools"),
    ("raccoon", "the raccoon stands there with folded hands"),
    ("raccoonWash", "the raccoon bends down and washes his hands"),
    ("raccoonCaught", "the raccoon has been caught and holds his hands up"),
    ("raccoonLoot", "the raccoon grins and lifts something over his head"),
    ("raccoonSleep", "the raccoon sleeps, curled up"),
    ("raccoonAngry", "the raccoon is angry and shows his fists"),
];

#[derive(Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Ideas {
    pub notes: Vec<String>,
    /// Each the name of a picture, a line above it and a line below.
    pub memes: Vec<Vec<String>>,
}

/// Asks for new ones in the language and the tone of those in `like`.
pub async fn ideas(brain: Brain, folder: &str, like: &Ideas, host: &Host) -> Result<Ideas, Problem> {
    let late = Problem::no_answer(&brain.address);
    let answer = timeout(PATIENCE, ponder(brain, folder, request(like), host)).await.unwrap_or(Err(late))?;
    read(&answer).ok_or_else(|| Problem::said("The answer holds no notes and memes."))
}

fn request(like: &Ideas) -> String {
    let shows = |name: &str| PICTURES.iter().find(|(known, _)| *known == name).map(|(_, shows)| *shows);
    let pictures: BTreeSet<_> = like.memes.iter().filter_map(|meme| meme.first()).collect();
    let pictures: String = pictures.iter().filter_map(|name| Some(format!("- {name}: {}\n", shows(name)?))).collect();
    let notes = if like.notes.is_empty() {
        "Leave the list of notes empty."
    } else {
        "Write 20 notes. A note is one or two short sentences, at most 150 characters, that she leaves on the screen."
    };
    let examples = json!(like);
    format!(
        "Make up new jokes for a pet that lives on a computer desktop. {notes} Write 10 memes. A meme is one of the \
         pictures below, a line above it and the punch line below it, each line at most 40 characters.\n\n\
         The pictures:\n{pictures}\n\
         The examples show the language, the tone and the form. Write in their language and repeat none of them. The \
         pet may tease, but keep it friendly and fit for children, and leave out real people, politics and religion. \
         Nothing may pass for a real message of the computer, such as a low battery, a lost file or a virus.\n\n\
         {examples}\n\n\
         Use no tools. Answer with one JSON object in the form of the examples and nothing else."
    )
}

/// Models like to wrap JSON into a sentence or a code block.
fn read(answer: &str) -> Option<Ideas> {
    let (from, to) = (answer.find('{')?, answer.rfind('}')?);
    let ideas: Ideas = serde_json::from_str(answer.get(from..=to)?).ok()?;
    (ideas != Ideas::default()).then_some(ideas)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn like() -> Ideas {
        Ideas { notes: vec!["Zwei Gänse gehen in eine Bar.".into()], memes: vec![vec!["chart".into(), "Brot".into(), "Steigt".into()]] }
    }

    #[test]
    fn the_request_names_the_pictures_there_are() {
        let request = request(&like());
        assert!(request.contains("chart: the goose presents") && request.contains("Zwei Gänse"));
        assert!(!request.contains("knife"));
        assert!(!super::request(&Ideas { notes: vec![], ..like() }).contains("20 notes"));
    }

    #[test]
    fn ideas_are_found_inside_a_code_block() {
        let answer = "Here you go:\n```json\n{\"notes\": [\"Honk.\"], \"memes\": [[\"chart\", \"a\", \"b\"]]}\n```";
        assert_eq!(read(answer).unwrap().notes, ["Honk."]);
        assert_eq!(read("I would rather not."), None);
        assert_eq!(read("{}"), None);
    }
}
