//! The goose on a web page. `src/web.js` builds a [`Shell`] around her, passes on what happens on
//! the page and carries out her deeds.

mod deeds;
mod letters;
mod lines;
mod paper;
mod pictures;
#[cfg(feature = "scene")]
mod scene;
mod survey;
mod tint;

use std::collections::HashMap;

use goose_core::kurbo::{Affine, Point, Rect, Size};
use goose_core::{
    Beat, Brain, Cursor, Effect, Event, Feed, Goose, Helper, Ideas, Input, Look, MenuAct, Moment, PanelAct, Settings, Start, WindowInFront,
    raccoon_pictures,
};
use js_sys::{Array, Date};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IntoDeserializer, value};
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, ImageBitmap};

use crate::deeds::deed;
use crate::paper::Paper;

#[derive(Deserialize)]
struct Opening {
    width: f64,
    height: f64,
    scale: f64,
    settings: Settings,
    words: String,
    memory: HashMap<String, String>,
    demo: bool,
    /// Anything from 0 to 1.
    seed: f64,
}

/// The goose, her canvas and the way between her and the page. Places on the page are in CSS pixels.
#[wasm_bindgen]
pub struct Shell {
    goose: Goose,
    paper: Paper,
    beats: Vec<f64>,
    band_plays: bool,
}

#[wasm_bindgen]
impl Shell {
    #[wasm_bindgen(constructor)]
    pub fn new(canvas: HtmlCanvasElement, opening: &str) -> Result<Shell, JsError> {
        let opening: Opening = serde_json::from_str(opening)?;
        let size = Size::new(opening.width, opening.height);
        let mut paper = Paper::new(canvas);
        paper.resize(size, opening.scale);
        fetch_ahead(&mut paper, opening.settings.helper);
        let goose = Goose::new(Start {
            size,
            settings: opening.settings,
            words: opening.words,
            moment: moment(),
            memory: opening.memory,
            letters: Box::new(paper.letters.clone()),
            real_pointer: false,
            moves_windows: true,
            copies_screen: true,
            can_quit: false,
            demo: opening.demo,
            seed: (opening.seed * u64::MAX as f64) as u64,
        });
        Ok(Self { goose, paper, beats: vec![], band_plays: false })
    }

    /// Lets some time pass and returns the deeds of the goose as JSON, if there are any.
    /// `second` is how far the band has come.
    pub fn step(&mut self, ms: f64, second: Option<f64>) -> Option<String> {
        let beat = second.and_then(|s| Beat::at(s, &self.beats));
        if beat.is_some() || self.band_plays {
            self.goose.input(Input::Band(beat));
        }
        self.band_plays = beat.is_some();
        let effects = self.goose.step(ms);
        if effects.contains(&Effect::AskScreenshot) {
            self.goose.input(Input::Screenshot(false));
        }
        let deeds: Vec<_> = effects.into_iter().filter_map(deed).collect();
        (!deeds.is_empty()).then(|| serde_json::Value::from(deeds).to_string())
    }

    /// Paints her and returns the names of pictures that are still missing.
    pub fn draw(&mut self) -> Vec<String> {
        self.paper.draw(&|canvas| self.goose.draw(canvas));
        self.paper.pictures.wanted()
    }

    pub fn picture(&mut self, name: String, picture: ImageBitmap) {
        self.paper.pictures.arrived(name, picture);
        self.paper.repaint();
    }

    pub fn missed(&mut self, name: &str) {
        self.paper.pictures.missed(name);
        self.paper.repaint();
    }

    /// The letters of another alphabet have arrived.
    pub fn fonts(&mut self) {
        self.paper.letters.measure_anew();
        self.paper.repaint();
    }

    /// The memes the user gave to the helper on the screen.
    pub fn memes(&mut self, memes: Vec<ImageBitmap>) {
        let sizes = memes.iter().map(|m| Size::new(m.width().into(), m.height().into())).collect();
        self.paper.pictures.bring(memes);
        self.goose.input(Input::Memes(sizes));
    }

    /// When every beat of the tune falls.
    pub fn tune(&mut self, beats: Vec<f64>) {
        self.beats = beats;
    }

    /// Her boxes as x, y, width and height, one after the other.
    pub fn reach(&self) -> Vec<f64> {
        self.goose.reach().iter().flat_map(|r| [r.x0, r.y0, r.width(), r.height()]).collect()
    }

    /// The cursor over her boxes, by its name in CSS.
    pub fn cursor(&self) -> String {
        match self.goose.cursor() {
            Cursor::Arrow => "default",
            Cursor::Hand => "pointer",
            Cursor::Grab => "grab",
            Cursor::Grabbing => "grabbing",
        }
        .into()
    }

    pub fn robbed(&self) -> bool {
        self.goose.robbed()
    }

    /// The left and top of the panel, the outline of its bubble and both numbers of its grip.
    pub fn seat(&self) -> Option<Array> {
        self.goose
            .panel()
            .map(|seat| Array::of5(&seat.at.x.into(), &seat.at.y.into(), &seat.outline.into(), &seat.grip.x.into(), &seat.grip.y.into()))
    }

    /// How the stage has been moved, as the numbers of a matrix in CSS, unless it is where it belongs.
    pub fn sway(&self) -> Option<Vec<f64>> {
        let sway = self.goose.sway();
        (sway != Affine::IDENTITY).then(|| sway.as_coeffs().to_vec())
    }

    pub fn resize(&mut self, width: f64, height: f64, scale: f64) {
        let size = Size::new(width, height);
        self.paper.resize(size, scale);
        self.goose.input(Input::Resize(size));
    }

    pub fn settings(&mut self, json: &str) -> Result<(), JsError> {
        let settings: Settings = read(json)?;
        fetch_ahead(&mut self.paper, settings.helper);
        self.goose.input(Input::Settings(Box::new(settings)));
        Ok(())
    }

    pub fn words(&mut self, json: String) {
        self.goose.input(Input::Words(json));
    }

    /// `duty` says whether this page is the one that looks after the reminders and the news.
    pub fn clock(&mut self, duty: bool) {
        self.goose.input(if duty { Input::Clock(moment()) } else { Input::Time(moment()) });
    }

    /// What another page has kept since this one was opened.
    pub fn recall(&mut self, memory: &str) -> Result<(), JsError> {
        self.goose.input(Input::Memory(read(memory)?));
        Ok(())
    }

    /// The brain is behind a password this page does not know.
    pub fn locked(&mut self) {
        self.goose.input(Input::Locked);
    }

    pub fn calm(&mut self, calm: bool) {
        self.goose.input(Input::Calm(calm));
    }

    pub fn dark(&mut self, dark: bool) {
        self.goose.input(Input::Dark(dark));
    }

    /// `cursor` is the one CSS gives to whatever lies under the pointer.
    pub fn pointer(&mut self, x: f64, y: f64, cursor: &str) {
        self.goose.input(Input::Pointer(Point::new(x, y), look(cursor)));
    }

    pub fn press(&mut self, x: f64, y: f64) {
        self.goose.input(Input::Press(Point::new(x, y)));
    }

    pub fn release(&mut self, x: f64, y: f64) {
        self.goose.input(Input::Release(Point::new(x, y)));
    }

    #[wasm_bindgen(js_name = rightClick)]
    pub fn right_click(&mut self, x: f64, y: f64) {
        self.goose.input(Input::RightClick(Point::new(x, y)));
    }

    pub fn menu(&mut self, act: &str) -> Result<(), JsError> {
        let act: Result<MenuAct, value::Error> = MenuAct::deserialize(act.into_deserializer());
        self.goose.input(Input::Menu(act?));
        Ok(())
    }

    pub fn escape(&mut self) {
        self.goose.input(Input::Escape);
    }

    #[wasm_bindgen(js_name = panelSize)]
    pub fn panel_size(&mut self, width: f64, height: f64) {
        self.goose.input(Input::PanelSize(Size::new(width, height)));
    }

    pub fn panel(&mut self, act: &str) -> Result<(), JsError> {
        self.goose.input(Input::Panel(read::<PanelAct>(act)?));
        Ok(())
    }

    /// News of a task from the brain, as the socket brings them.
    pub fn brain(&mut self, task: u32, news: &str) -> Result<(), JsError> {
        self.goose.input(Input::Brain(task, read::<Brain>(news)?));
        Ok(())
    }

    /// The window in front as left, top, width and height, if there is one.
    pub fn front(&mut self, place: Option<Vec<f64>>) {
        let window = place.map(|p| WindowInFront { id: 0, place: Rect::from_origin_size((p[0], p[1]), (p[2], p[3])) });
        self.goose.input(Input::Front(window));
    }

    /// `unread` are the ids of the calendars that could not be read.
    pub fn agenda(&mut self, events: &str, unread: &str) -> Result<(), JsError> {
        self.goose.input(Input::Agenda { events: read::<Vec<Event>>(events)?, unread: read(unread)? });
        Ok(())
    }

    pub fn feeds(&mut self, feeds: &str) -> Result<(), JsError> {
        self.goose.input(Input::Feeds(read::<Vec<Feed>>(feeds)?));
        Ok(())
    }

    /// Notes and memes the brain made up.
    pub fn ideas(&mut self, ideas: &str) -> Result<(), JsError> {
        self.goose.input(Input::Ideas(read::<Ideas>(ideas)?));
        Ok(())
    }

    /// Whether the word that goes with a letter arrived.
    pub fn replied(&mut self, id: u32, arrived: bool) {
        self.goose.input(Input::Replied(id, arrived));
    }

    pub fn poke(&mut self, what: String) {
        self.goose.input(Input::Poke(what));
    }
}

/// A pose of the raccoon takes several pictures, and he would show up in pieces while they arrive.
fn fetch_ahead(paper: &mut Paper, who: Option<Helper>) {
    if who == Some(Helper::Raccoon) {
        raccoon_pictures().for_each(|name| paper.pictures.ask(name));
    }
}

fn read<T: DeserializeOwned>(json: &str) -> Result<T, JsError> {
    Ok(serde_json::from_str(json)?)
}

fn look(cursor: &str) -> Look {
    if cursor.contains("pointer") || cursor.contains("grab") {
        Look::Hand
    } else if cursor.contains("text") {
        Look::Beam
    } else {
        Look::Arrow
    }
}

fn moment() -> Moment {
    let now = Date::new_0();
    let midnight = Date::new(&now);
    midnight.set_hours(0);
    midnight.set_minutes(0);
    midnight.set_seconds(0);
    midnight.set_milliseconds(0);
    Moment {
        unix: now.get_time(),
        midnight: midnight.get_time(),
        minute: now.get_hours() * 60 + now.get_minutes(),
        weekday: now.get_day(),
        month: now.get_month() + 1,
        day: now.get_date(),
        idle: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_looks_like_the_cursor_of_the_page() {
        let looks = ["pointer", "grabbing", "vertical-text", "auto"].map(look);
        assert_eq!(looks, [Look::Hand, Look::Hand, Look::Beam, Look::Arrow]);
    }
}
