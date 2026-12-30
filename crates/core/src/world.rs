use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use fastrand::Rng;
use kurbo::{Point, Size, Vec2};
use peniko::Color;

use crate::art::rgb;
use crate::bubble::Bubble;
use crate::canvas::{Align, Block, Font, Typesetter};
use crate::figure::{Act, Body};
use crate::habits::Habits;
use crate::ideas::Muse;
use crate::mind::{Errand, Perch, Program};
use crate::news::News;
use crate::pranks::scraps::Card;
use crate::pranks::wild::Sway;
use crate::reminders::Watch;
use crate::script::{Script, next_frame};
use crate::settings::{Helper, Mode, Settings, Theme};
use crate::shell::{Beat, Cue, Effect, Look, Moment, WindowInFront};
use crate::sound::Mouth;
use crate::stage::{Depth, Id, Node, Stage};
use crate::tasks::Tasks;
use crate::words::{Words, from_the_right};

pub(crate) enum Drag {
    Her { from: Point, start: Point, moved: bool },
    Thing { id: Id, grip: Vec2 },
}

/// Everything there is at one moment.
pub(crate) struct World {
    /// Milliseconds since the start.
    pub now: f64,
    /// Seconds since the last frame, and never many.
    pub dt: f64,
    pub size: Size,
    pub moment: Moment,
    pub settings: Settings,
    pub words: Words,
    pub rng: Rng,
    pub letters: RefCell<Box<dyn Typesetter>>,
    pub who: Option<Helper>,
    pub g: Body,
    pub stage: Stage,
    pub bubble: Option<Bubble>,
    /// How many questions she has asked.
    pub questions: Id,
    /// Which of the buttons in the bubble was pressed.
    pub answered: Option<usize>,
    pub errand: Option<Errand>,
    pub program: Program,
    /// Where she stays in quiet mode, if that is not the corner.
    pub perch: Option<Perch>,
    /// Her text field is open.
    pub open: bool,
    /// A film or a game fills the screen, so she keeps out of the way.
    pub aside: bool,
    pub full_screen: bool,
    /// The whole screen takes the pointer, not only she and her things.
    pub captive: bool,
    /// The system asks for less motion.
    pub calm: bool,
    /// The system prefers dark windows.
    pub dark: bool,
    /// When a knock shook everything.
    pub shaken: Option<f64>,
    /// How a prank moves everything on the stage.
    pub sway: Option<Sway>,
    /// When the button last went down.
    pub pressed: f64,
    pub drag: Option<Drag>,
    pub pointer: Point,
    /// What the pointer looks like right now.
    pub look: Look,
    /// In the browser she can only draw a pointer, on the desktop she has the real one.
    pub real_pointer: bool,
    pub moves_windows: bool,
    pub copies_screen: bool,
    pub can_quit: bool,
    pub voice: Option<(Mouth, f64)>,
    /// Until then somebody wants to hear what he tries out in the settings, whatever the time.
    pub tried: f64,
    pub loops: HashMap<&'static str, f64>,
    pub band: Option<Beat>,
    pub hands: HashMap<String, Vec<Vec<String>>>,
    /// How large the user's own memes are.
    pub memes: Vec<Size>,
    /// The memes still to come.
    pub pile: Vec<Card>,
    /// The answers of the shell to what she asked last.
    pub in_front: Option<Option<WindowInFront>>,
    pub screenshot: Option<bool>,
    pub tasks: Tasks,
    pub watch: Watch,
    pub news: News,
    pub ideas: Muse,
    pub habits: Habits,
    pub effects: Vec<Effect>,
}

impl World {
    pub fn wild(&self) -> bool {
        self.settings.mode == Mode::Steroids
    }

    pub fn quiet(&self) -> bool {
        self.settings.is_quiet()
    }

    pub fn busy(&self) -> bool {
        self.errand.is_some() || self.open
    }

    /// Whatever she was up to is over, wherever her feet are.
    fn stand_still(&mut self) {
        self.errand = None;
        self.g.target = None;
        if self.g.act == Act::Walk {
            self.act(Act::Idle, None);
        }
    }

    pub fn is_goose(&self) -> bool {
        self.who == Some(Helper::Goose)
    }

    pub fn is_booh(&self) -> bool {
        self.who == Some(Helper::Booh)
    }

    /// The texts of whoever is here, where they differ from hers.
    pub fn own(&self, key: &str) -> String {
        let whose = match self.who {
            Some(Helper::Booh) => "Booh",
            Some(Helper::Raccoon) => "Raccoon",
            _ => "",
        };
        let own = format!("{key}{whose}");
        if self.words.has(&own) { own } else { key.into() }
    }

    /// The accent and the ink that can be read on it.
    pub fn tint(&self) -> (Color, Color) {
        let hex = self.settings.accent.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0xfcc419);
        let part = |shift: u32| f64::from((hex >> shift) & 255).powf(2.2) / 255f64.powf(2.2);
        let light = 0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0);
        (rgb(hex), rgb(if light > 0.18 { 0x1b1a17 } else { 0xffffff }))
    }

    pub fn is_dark(&self) -> bool {
        match self.settings.theme {
            Theme::System => self.dark,
            theme => theme == Theme::Dark,
        }
    }

    /// The ground of a window and the ink on it.
    pub fn paper(&self) -> (Color, Color) {
        if self.is_dark() { (rgb(0x26251f), rgb(0xf1ede4)) } else { (rgb(0xfffdf8), rgb(0x2b2a27)) }
    }

    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.rng.f64() * (hi - lo).max(0.)
    }

    pub fn chance(&mut self, odds: f64) -> bool {
        self.rng.f64() < odds
    }

    pub fn block(&self, text: impl Into<String>, font: Font, width: f64, align: Align) -> Block {
        self.set(text.into(), font, width, align, false)
    }

    pub fn set(&self, mut text: String, font: Font, width: f64, align: Align, balance: bool) -> Block {
        // Otherwise a Latin word at the start would have the whole line run from the left.
        let latin_first = text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| !from_the_right(c));
        if latin_first && self.words.run_leftward() && text.contains(from_the_right) {
            text.insert(0, '\u{200f}');
        }
        let size = self.letters.borrow_mut().measure(&text, font, width, balance);
        Block { text, font, align, balance, size }
    }

    /// Deals one of the texts under a key, and repeats none before all of them were used.
    pub fn deal(&mut self, key: &str) -> Vec<String> {
        let key = self.own(key);
        if self.hands.get(&key).is_none_or(Vec::is_empty) {
            let mut hand = if key == "notes" { self.all_notes() } else { self.words.lines(&key) };
            self.rng.shuffle(&mut hand);
            self.hands.insert(key.clone(), hand);
        }
        self.hands.get_mut(&key).and_then(Vec::pop).unwrap_or_default()
    }

    pub fn deal_text(&mut self, key: &str) -> String {
        self.deal(key).into_iter().next().unwrap_or_default()
    }

    pub fn text(&self, path: &str) -> String {
        self.words.text(&self.own(path), &[])
    }
}

/// What a prank gets to play with. Clones share the same world.
#[derive(Clone)]
pub(crate) struct Play(Rc<Inner>);

struct Inner {
    world: RefCell<World>,
    errand: RefCell<Option<Script>>,
    /// Goes up whenever an errand ends early, so one that ends itself is not put back.
    dropped: Cell<u32>,
    side: RefCell<Vec<Script>>,
}

impl Play {
    pub fn new(world: World) -> Self {
        Self(Rc::new(Inner { world: RefCell::new(world), errand: RefCell::default(), dropped: Cell::new(0), side: RefCell::default() }))
    }

    /// The world for the length of one call.
    pub fn with<T>(&self, f: impl FnOnce(&mut World) -> T) -> T {
        f(&mut self.0.world.borrow_mut())
    }

    pub fn now(&self) -> f64 {
        self.with(|w| w.now)
    }

    /// Starts a script nothing interrupts.
    pub fn aside(&self, script: impl Future<Output = ()> + 'static) {
        self.0.side.borrow_mut().push(Box::pin(script));
    }

    /// Starts a prank unless she is busy. It ends where it stands as soon as something interrupts her,
    /// and what it has to put right then belongs into [`Play::at_the_end`].
    pub fn perform<F: Future<Output = ()> + 'static>(&self, script: impl FnOnce(Play) -> F) {
        if self.with(|w| w.busy()) {
            return;
        }
        self.with(|w| w.errand = Some(Errand::default()));
        let (play, script) = (self.clone(), script(self.clone()));
        *self.0.errand.borrow_mut() = Some(Box::pin(async move {
            script.await;
            play.with(|w| {
                w.stand_still();
                w.g.pause = w.g.pause.max(2500. * w.patience());
            });
        }));
    }

    pub fn drop_everything(&self) {
        self.0.dropped.set(self.0.dropped.get() + 1);
        // What a prank puts right on its way out may still look at its errand.
        drop(self.0.errand.take());
        self.with(World::stand_still);
    }

    /// Runs when the guard goes, whether the prank came to its end or not.
    pub fn at_the_end<F: FnOnce(&Play)>(&self, tidy: F) -> Guard<F> {
        Guard(self.clone(), Some(tidy))
    }

    pub fn go_on(&self) {
        let errand = self.0.errand.take();
        if let Some(mut script) = errand {
            let before = self.0.dropped.get();
            let over = crate::script::go_on(&mut script);
            if !over && self.0.dropped.get() == before {
                *self.0.errand.borrow_mut() = Some(script);
            }
        }
        let mut side = self.0.side.take();
        side.retain_mut(|script| !crate::script::go_on(script));
        self.0.side.borrow_mut().splice(0..0, side);
    }

    pub async fn wait(&self, ms: f64) {
        let until = self.now() + ms;
        while self.now() < until {
            next_frame().await;
        }
    }

    /// Walks her there and comes back once she has arrived.
    pub async fn walk(&self, x: f64, y: f64) {
        self.with(|w| {
            w.g.target = Some(Point::new(x, y));
            w.g.arrived = false;
        });
        while !self.with(|w| w.g.arrived) {
            next_frame().await;
        }
    }

    pub async fn walk_to(&self, at: Point) {
        self.walk(at.x, at.y).await;
    }

    /// The window in front, if there is one she may shove.
    pub async fn front(&self) -> Option<WindowInFront> {
        self.with(|w| {
            w.in_front = None;
            w.effects.push(Effect::AskFront);
        });
        loop {
            next_frame().await;
            if let Some(found) = self.with(|w| w.in_front.take()) {
                return found;
            }
        }
    }

    /// Asks for a picture of the screen and says whether there is one now.
    pub async fn screenshot(&self) -> bool {
        self.with(|w| {
            w.screenshot = None;
            w.effects.push(Effect::AskScreenshot);
        });
        loop {
            next_frame().await;
            if let Some(there) = self.with(|w| w.screenshot.take()) {
                return there;
            }
        }
    }

    pub fn put(&self, node: Node, depth: Depth) -> Id {
        self.with(|w| w.stage.put(node, depth, w.now))
    }

    pub fn remove(&self, id: Id) {
        self.with(|w| w.stage.remove(id));
    }

    pub fn node<T>(&self, id: Id, f: impl FnOnce(&mut Node) -> T) -> Option<T> {
        self.with(|w| w.stage.get_mut(id).map(f))
    }

    pub fn errand(&self, f: impl FnOnce(&mut Errand)) {
        self.with(|w| w.errand.as_mut().map(f));
    }

    pub fn act(&self, act: Act, ms: Option<f64>) {
        self.with(|w| w.act(act, ms));
    }

    pub fn sound(&self, name: &str) {
        self.with(|w| w.sound(name));
    }

    pub fn cue(&self, cue: Cue) {
        self.with(|w| w.cue(cue));
    }

    /// Says one of the lines under a key.
    pub fn say(&self, key: &str, ms: f64) {
        self.with(|w| {
            let line = w.deal_text(key);
            w.shout(line, ms);
        });
    }
}

pub(crate) struct Guard<F: FnOnce(&Play)>(Play, Option<F>);

impl<F: FnOnce(&Play)> Drop for Guard<F> {
    fn drop(&mut self) {
        if let Some(tidy) = self.1.take() {
            tidy(&self.0);
        }
    }
}
