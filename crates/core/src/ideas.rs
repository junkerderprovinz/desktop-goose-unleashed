//! Notes and memes her brain makes up, a new batch every day.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::shell::{Effect, Ideas};
use crate::world::World;

const IDEAS: &str = "goose-ideas";
/// A brain that gave no answer is left alone for so long.
const RETRY: f64 = 60. * 60_000.;
/// How many letters fit on a note, and on either side of the picture.
const NOTE: usize = 200;
const LINE: usize = 70;

/// What came in last.
#[derive(Default, Deserialize, Serialize)]
struct Batch {
    day: f64,
    /// Whose jokes they are and in which language, told by the first line of her own memes.
    like: String,
    ideas: Ideas,
}

#[derive(Default)]
pub(crate) struct Muse {
    batch: Batch,
    /// When she asked last, for whom, and which brain.
    asked: Option<(f64, String, Value)>,
}

impl Muse {
    pub fn new(memory: &HashMap<String, String>) -> Self {
        let batch = memory.get(IDEAS).and_then(|text| serde_json::from_str(text).ok()).unwrap_or_default();
        Self { batch, asked: None }
    }
}

impl World {
    fn meme_lines(&self) -> Vec<Vec<String>> {
        self.words.lines(&self.own("memes"))
    }

    fn like(&self) -> String {
        self.meme_lines().first().map(|parts| parts.join(" ")).unwrap_or_default()
    }

    /// The batch, if it fits who she is and what she speaks.
    fn fresh(&self) -> Option<&Ideas> {
        let batch = &self.ideas.batch;
        (self.settings.ideas && batch.like == self.like()).then_some(&batch.ideas)
    }

    /// All the notes she has to choose from.
    pub(crate) fn all_notes(&self) -> Vec<Vec<String>> {
        let fresh = self.fresh().into_iter().flat_map(|ideas| &ideas.notes).map(|note| vec![note.clone()]);
        self.words.lines("notes").into_iter().chain(fresh).collect()
    }

    pub(crate) fn all_memes(&self) -> Vec<Vec<String>> {
        let fresh = self.fresh().into_iter().flat_map(|ideas| &ideas.memes).cloned();
        self.meme_lines().into_iter().chain(fresh).collect()
    }

    /// Forgets the order of the notes and memes, so the next one comes from everything there is.
    pub(crate) fn shuffle_papers(&mut self) {
        self.hands.remove("notes");
        self.pile.clear();
    }

    pub(crate) fn ask_for_ideas(&mut self) {
        let settings = &self.settings;
        let papers = settings.allows("meme") || (self.is_goose() && settings.allows("note"));
        let thinks = settings.brains.iter().any(|brain| brain["id"] == settings.brain);
        if !settings.ideas || settings.is_quiet() || self.who.is_none() || !papers || !thinks {
            return;
        }
        let (now, day, like) = (self.moment.unix, self.moment.midnight, self.like());
        let batch = &self.ideas.batch;
        let lately = self
            .ideas
            .asked
            .as_ref()
            .is_some_and(|(at, whom, brain)| (0. ..RETRY).contains(&(now - at)) && *whom == like && *brain == settings.brain);
        if lately || (batch.day == day && batch.like == like) {
            return;
        }
        self.ideas.asked = Some((now, like, settings.brain.clone()));
        // The last batch goes along, or the brain would tell the same jokes every day.
        let notes = if self.is_goose() { self.all_notes().concat() } else { vec![] };
        self.effects.push(Effect::Ideas(Ideas { notes, memes: self.all_memes() }));
    }

    /// Keeps what she can draw. A batch without anything of use counts as no answer.
    pub(crate) fn take_ideas(&mut self, ideas: Ideas) {
        let Some((_, like, _)) = &self.ideas.asked else { return };
        let own = self.meme_lines();
        let fits = |text: &str, most: usize| !text.trim().is_empty() && text.chars().count() <= most;
        let can_draw = |meme: &Vec<String>| {
            let [picture, above, below] = meme.as_slice() else { return false };
            own.iter().any(|known| known[0] == *picture) && fits(above, LINE) && fits(below, LINE)
        };
        let notes: Vec<_> = ideas.notes.into_iter().filter(|note| fits(note, NOTE)).collect();
        let memes: Vec<_> = ideas.memes.into_iter().filter(can_draw).collect();
        if memes.is_empty() {
            return;
        }
        self.ideas.batch = Batch { day: self.moment.midnight, like: like.clone(), ideas: Ideas { notes, memes } };
        let value = serde_json::to_string(&self.ideas.batch).unwrap();
        self.effects.push(Effect::Keep { key: IDEAS, value });
        self.shuffle_papers();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Goose;
    use crate::goose::tests::{goose, settings};
    use crate::shell::{Input, Moment};

    /// Lets the clock tick and returns what she asked the brain for.
    fn asked(goose: &mut Goose, days: f64, hours: f64) -> Vec<Ideas> {
        let midnight = 1e12 + days * 86_400_000.;
        goose.input(Input::Clock(Moment {
            unix: midnight + hours * 3_600_000.,
            midnight,
            minute: (hours * 60.) as u32,
            ..Moment::default()
        }));
        let ideas = |effect| if let Effect::Ideas(like) = effect { Some(like) } else { None };
        goose.step(16.).into_iter().filter_map(ideas).collect()
    }

    fn batch() -> Ideas {
        let meme = |picture: &str, above: &str| vec![picture.into(), above.into(), "Honk.".into()];
        Ideas {
            notes: vec!["I alphabetised your crumbs.".into(), "long ".repeat(60)],
            memes: vec![meme("chart", "Naps"), meme("submarine", "Dive"), meme("honk", &"long ".repeat(20))],
        }
    }

    #[test]
    fn once_a_day_she_asks_for_more_of_what_she_has() {
        let mut goose = goose(json!({ "ideas": true }));
        let first = asked(&mut goose, 0., 9.);
        assert_eq!(first.len(), 1);
        assert!(first[0].notes.iter().any(|note| note.contains("saved Rome")));
        assert!(first[0].memes.iter().any(|meme| meme[1] == "No bread?"));
        assert!(asked(&mut goose, 0., 9.5).is_empty());
        assert_eq!(asked(&mut goose, 0., 10.5).len(), 1, "nobody answered");
        assert_eq!(asked(&mut goose, 0., 8.).len(), 1, "the clock was set back");
        goose.input(Input::Ideas(batch()));
        assert!(asked(&mut goose, 0., 23.).is_empty());
        let next = asked(&mut goose, 1., 1.);
        assert!(next[0].notes.contains(&"I alphabetised your crumbs.".into()));
    }

    #[test]
    fn new_ideas_come_on_top_of_her_own() {
        let mut goose = goose(json!({ "ideas": true }));
        asked(&mut goose, 0., 9.);
        let count = |goose: &Goose| goose.play.with(|w| (w.all_notes().len(), w.all_memes().len()));
        let (notes, memes) = count(&goose);
        goose.input(Input::Ideas(batch()));
        assert_eq!(count(&goose), (notes + 1, memes + 1), "only what fits on the paper and has a picture");
        let dealt = |goose: &Goose| goose.play.with(|w| (0..=notes).map(|_| w.deal_text("notes")).collect::<Vec<_>>());
        assert!(dealt(&goose).contains(&"I alphabetised your crumbs.".into()));
        goose.input(Input::Settings(Box::new(settings(json!({ "ideas": false })))));
        assert_eq!(count(&goose), (notes, memes));
        assert!(!dealt(&goose).contains(&"I alphabetised your crumbs.".into()));
    }

    #[test]
    fn the_ghost_gets_ideas_of_his_own() {
        let mut goose = goose(json!({ "ideas": true }));
        asked(&mut goose, 0., 9.);
        goose.input(Input::Ideas(batch()));
        goose.input(Input::Settings(Box::new(settings(json!({ "ideas": true, "helper": "booh" })))));
        for _ in 0..600 {
            goose.step(16.);
        }
        let ghost = asked(&mut goose, 0., 9.1);
        assert!(ghost[0].notes.is_empty() && ghost[0].memes.iter().all(|meme| meme[0].starts_with("ghost")));
        assert!(goose.play.with(|w| w.all_memes().iter().all(|meme| meme[1] != "Naps")));
    }

    #[test]
    fn nobody_is_asked_for_papers_she_never_brings() {
        let without = [
            json!({}),
            json!({ "ideas": true, "mode": "quiet" }),
            json!({ "ideas": true, "brains": [] }),
            json!({ "ideas": true, "pranks": { "note": false, "meme": false } }),
        ];
        for change in without {
            assert!(asked(&mut goose(change.clone()), 0., 9.).is_empty(), "{change}");
        }
    }

    #[test]
    fn the_batch_of_the_day_outlives_a_restart() {
        let mut goose = goose(json!({ "ideas": true }));
        asked(&mut goose, 0., 9.);
        goose.input(Input::Ideas(batch()));
        let kept = goose.step(16.).into_iter().find_map(|effect| match effect {
            Effect::Keep { key: IDEAS, value } => Some(value),
            _ => None,
        });
        let memory = HashMap::from([(IDEAS.into(), kept.unwrap())]);
        goose.play.with(|w| w.ideas = Muse::new(&memory));
        assert!(asked(&mut goose, 0., 12.).is_empty());
        assert!(goose.play.with(|w| w.all_memes().iter().any(|meme| meme[1] == "Naps")));
    }
}
