use std::cell::RefCell;
use std::collections::HashMap;
use std::iter;

use kurbo::{Affine, Point, Rect, Size, Vec2};

use crate::bubble::{Side, beside, grip, seat, side};
use crate::canvas::{Canvas, Group, Typesetter};
use crate::figure::{Act, Body};
use crate::habits::{self, Habits};
use crate::ideas::Muse;
use crate::mind::{self, Perch, Program, held, kept};
use crate::news::News;
use crate::pranks;
use crate::reminders::{self, Watch};
use crate::settings::{Helper, Settings};
use crate::shell::{Cursor, Effect, Input, Look, MenuAct, Moment, Seat};
use crate::stage::{Hit, Id, Kind, Stage};
use crate::tasks::Tasks;
use crate::words::Words;
use crate::world::{Drag, Play, World};

/// What she needs to know before she takes her first step.
pub struct Start {
    pub size: Size,
    pub settings: Settings,
    /// See [`Input::Words`].
    pub words: String,
    pub moment: Moment,
    /// What she kept, by the keys of [`Effect::Keep`].
    pub memory: HashMap<String, String>,
    pub letters: Box<dyn Typesetter>,
    /// She can move the pointer of the system. Without that she carries off a drawing of it.
    pub real_pointer: bool,
    /// She can shove the windows of other programs.
    pub moves_windows: bool,
    /// There is a picture of the screen, or a page, that she can tilt.
    pub copies_screen: bool,
    /// She is a program of her own and not part of a page.
    pub can_quit: bool,
    /// No brain is connected, so the tasks are only played.
    pub demo: bool,
    pub seed: u64,
}

pub struct Goose {
    pub(crate) play: Play,
    /// The size of the panel, once the shell has measured it.
    panel: Option<Size>,
}

impl Goose {
    pub fn new(start: Start) -> Self {
        let Start { size, settings, words, moment, memory, letters, demo, seed, .. } = start;
        let Start { real_pointer, moves_windows, copies_screen, can_quit, .. } = start;
        let pointer = (size.to_vec2() / 2.).to_point();
        let at = Point::new(140., size.height - 220.);
        let play = Play::new(World {
            now: 0.,
            dt: 0.,
            size,
            moment,
            who: settings.helper,
            settings,
            words: read(&words),
            rng: fastrand::Rng::with_seed(seed),
            letters: RefCell::new(letters),
            g: Body::new(at),
            stage: Stage::default(),
            bubble: None,
            questions: 0,
            answered: None,
            errand: None,
            program: Program::default(),
            perch: Perch::recall(&memory),
            open: false,
            aside: false,
            full_screen: false,
            captive: false,
            calm: false,
            dark: false,
            shaken: None,
            sway: None,
            pressed: f64::MIN,
            drag: None,
            pointer,
            look: Look::default(),
            real_pointer,
            moves_windows,
            copies_screen,
            can_quit,
            voice: None,
            tried: f64::MIN,
            loops: HashMap::new(),
            band: None,
            hands: HashMap::new(),
            memes: vec![],
            pile: vec![],
            in_front: None,
            screenshot: None,
            tasks: Tasks::new(demo),
            watch: Watch::new(moment.unix, pointer, &memory),
            news: News::new(&memory),
            ideas: Muse::new(&memory),
            habits: Habits::new(at, pointer, &memory),
            effects: vec![],
        });
        play.with(|w| {
            w.volume();
            w.read_calendars();
            w.read_feeds();
        });
        Self { play, panel: None }
    }

    pub fn input(&mut self, input: Input) {
        let play = &self.play;
        match input {
            Input::Resize(size) => play.with(|w| w.resize(size)),
            Input::Settings(settings) => {
                if play.with(|w| settings.helper != w.who) {
                    lay_out(play, vec![]);
                }
                let was = play.with(|w| {
                    let was = (w.who, w.settings.mode);
                    if settings.helper != w.who {
                        w.pile.clear();
                    }
                    let mischief = |s: &Settings| (s.helper, s.mode, s.pranks.clone());
                    if mischief(&settings) != mischief(&w.settings) {
                        w.program = Program::default();
                    }
                    if settings.ideas != w.settings.ideas {
                        w.shuffle_papers();
                    }
                    w.settings = *settings;
                    w.volume();
                    w.read_calendars();
                    w.read_feeds();
                    was
                });
                mind::follow(play, was);
                self.make_room();
            }
            Input::Words(words) => play.with(|w| {
                w.words = read(&words);
                w.hands.clear();
                w.pile.clear();
                w.show_panel();
            }),
            Input::Clock(moment) => {
                play.with(|w| w.tell_time(moment));
                reminders::look(play);
            }
            Input::Time(moment) => play.with(|w| w.tell_time(moment)),
            Input::Memory(memory) => play.with(|w| w.recall(&memory)),
            Input::Locked => play.ask_password(),
            Input::Pointer(at, look) => self.point(at, look),
            Input::Press(at) => self.press(at),
            Input::Release(at) => self.release(at),
            Input::RightClick(at) => play.with(|w| w.show_menu(at)),
            Input::Menu(act) => pick(play, act),
            Input::Escape => {
                play.with(|w| w.effects.push(Effect::NoMenu));
                if play.with(|w| w.open) {
                    play.close_panel();
                }
            }
            Input::PanelSize(size) => {
                self.panel = Some(size);
                play.with(|w| w.face_the_panel(size));
            }
            Input::Panel(act) => play.panel(act),
            Input::Brain(task, news) => {
                if play.with(|w| w.round()) == Some(task) {
                    play.with(|w| w.news(news));
                    play.carry_on();
                }
            }
            Input::Front(window) => play.with(|w| w.in_front = Some(window)),
            Input::Screenshot(there) => play.with(|w| w.screenshot = Some(there)),
            Input::Calm(calm) => play.with(|w| w.calm = calm),
            Input::Dark(dark) => play.with(|w| w.dark = dark),
            Input::FullScreen(full) => {
                play.with(|w| w.full_screen = full);
                self.make_room();
            }
            Input::Memes(sizes) => lay_out(play, sizes),
            Input::Agenda { events, unread } => play.with(|w| w.agenda(events, &unread)),
            Input::Feeds(feeds) => play.hear(feeds),
            Input::Ideas(ideas) => play.with(|w| w.take_ideas(ideas)),
            Input::Replied(id, arrived) => play.replied(id, arrived),
            Input::Band(beat) => play.with(|w| w.band = beat),
            Input::Poke(what) => poke(play, &what),
            Input::Molted => reminders::molt(play),
            Input::Newer { version, page } => reminders::point_to(play, version, page),
        }
        if self.play.with(|w| !w.open) {
            self.panel = None;
        }
    }

    // Nothing of hers shows while a film or a game fills the screen.
    fn make_room(&self) {
        let play = &self.play;
        let aside = play.with(|w| w.full_screen && w.settings.fullscreen);
        if play.with(|w| w.aside == aside) {
            return;
        }
        if aside {
            play.drop_everything();
        }
        play.with(|w| {
            w.aside = aside;
            w.volume();
            w.effects.push(Effect::StepAside(aside));
        });
    }

    fn point(&self, at: Point, look: Look) {
        let play = &self.play;
        let (picked_up, over) = play.with(|w| {
            (w.pointer, w.look) = (at, look);
            (w.drag_to(at), w.stage.under(at))
        });
        if picked_up {
            play.drop_everything();
            play.with(|w| {
                // The end of a prank may have put her somewhere else.
                w.drag_to(at);
                match w.who {
                    Some(Helper::Booh) => w.sound("moan"),
                    Some(Helper::Raccoon) => w.take_of("chirp", 3, 1.),
                    _ => w.sound("hiss"),
                }
                w.act(Act::Carried, None);
            });
        }
        if let Some((_, inside, touch)) = over {
            touch(play, inside);
        }
    }

    fn press(&self, at: Point) {
        let play = &self.play;
        if play.with(|w| w.errand.as_ref().is_some_and(|e| e.pointer)) {
            play.drop_everything();
        }
        let hit = play.with(|w| {
            w.effects.push(Effect::NoMenu);
            (w.pointer, w.pressed) = (at, w.now);
            w.whats_at(at)
        });
        match hit {
            Some(Target::Answer(i)) => play.with(|w| w.answered = Some(i)),
            Some(Target::Her) => play.with(|w| {
                // Hanging from the edge she is drawn one height below her frame.
                let low = if w.g.hanging { w.height() } else { 0. };
                let start = w.g.at + Vec2::new(0., low);
                w.drag = Some(Drag::Her { from: at, start, moved: false });
            }),
            Some(Target::Thing(Hit::Cross(id))) => throw_away(play, id),
            Some(Target::Thing(Hit::Thing(id, inside))) => {
                let tap = play.with(|w| w.stage.get(id).and_then(|n| n.tap_at(inside)));
                match tap {
                    Some(tap) => tap(play, inside),
                    None => pick_up(play, id, at),
                }
            }
            None => {}
        }
    }

    fn release(&self, at: Point) {
        let play = &self.play;
        let dropped = play.with(|w| {
            w.pointer = at;
            w.drag.take()
        });
        match dropped {
            Some(Drag::Her { moved, .. }) => {
                play.with(|w| {
                    w.act(Act::Idle, None);
                    if moved && w.quiet() {
                        w.settle();
                    }
                });
                if !moved {
                    if play.with(|w| w.open) {
                        play.close_panel()
                    } else {
                        play.open_panel()
                    }
                    play.with(World::startle);
                }
            }
            Some(Drag::Thing { id, .. }) if kind_of(play, id) == Some(Kind::Stick) => pranks::run_for(play, id),
            _ => {}
        }
    }

    /// Lets some milliseconds pass and returns what the shell has to do now.
    pub fn step(&mut self, ms: f64) -> Vec<Effect> {
        let play = &self.play;
        play.with(|w| {
            w.now += ms;
            w.dt = (ms / 1000.).min(0.05);
            if w.g.until.is_some_and(|until| w.now >= until) {
                w.act(Act::Idle, None);
            }
            w.bubble.take_if(|b| b.until.is_some_and(|until| w.now >= until));
        });
        play.go_on();
        if play.with(|w| w.who.is_some() && !w.aside) {
            if play.with(|w| !matches!(w.drag, Some(Drag::Her { .. }))) {
                mind::live(play);
            }
            play.with(World::show);
            habits::watch(play);
        }
        play.with(|w| {
            w.show_words();
            w.stage.sweep(w.now);
            std::mem::take(&mut w.effects)
        })
    }

    pub fn draw(&self, c: &mut dyn Canvas) {
        self.play.with(|w| {
            if w.who.is_none() || w.aside {
                return;
            }
            let knocks = w.shaken.map_or(f64::MAX, |since| (w.now - since) / 570.);
            let jolted = [0.12..0.33, 0.45..0.66, 0.78..1.].iter().any(|jolt| jolt.contains(&knocks));
            c.begin(Group::Move(Affine::translate(if jolted { Vec2::new(2., 1.) } else { Vec2::ZERO }) * w.swayed()));
            w.stage.draw_behind(w, c);
            w.draw_her(c);
            w.stage.draw_before(w, c);
            if let Some(bubble) = &w.bubble {
                bubble.draw(w, &w.speaker(), c);
            }
            c.end();
        });
    }

    /// How the whole stage has been moved while she tilts or shakes the screen.
    pub fn sway(&self) -> Affine {
        self.play.with(|w| w.swayed())
    }

    /// The boxes that take the pointer. Everywhere else it belongs to whatever lies below.
    pub fn reach(&self) -> Vec<Rect> {
        self.play.with(|w| {
            if w.who.is_none() || w.aside {
                return vec![];
            }
            if w.drag.is_some() || w.captive {
                return vec![w.size.to_rect()];
            }
            let mut boxes: Vec<Rect> = w.answers().collect();
            boxes.extend(w.stage.iter().flat_map(|n| n.reach()));
            boxes.extend((!w.g.hidden).then(|| w.her_box()));
            boxes
        })
    }

    /// What the pointer turns into where it is.
    pub fn cursor(&self) -> Cursor {
        self.play.with(|w| {
            if w.drag.is_some() {
                return Cursor::Grabbing;
            }
            match w.whats_at(w.pointer) {
                Some(Target::Her) if w.errand.as_ref().is_some_and(|e| e.brooding) => Cursor::Arrow,
                Some(Target::Her) => Cursor::Grab,
                Some(Target::Thing(Hit::Thing(id, inside))) if w.stage.get(id).is_some_and(|n| n.tap_at(inside).is_none()) => Cursor::Grab,
                Some(_) => Cursor::Hand,
                None => Cursor::Arrow,
            }
        })
    }

    /// She has the pointer, so the shell shows none.
    pub fn robbed(&self) -> bool {
        self.play.with(|w| w.errand.as_ref().is_some_and(|e| e.pointer))
    }

    /// What the tray offers at the moment.
    pub fn acts(&self) -> Vec<MenuAct> {
        self.play.with(|w| {
            let ask = (w.who.is_some() && !w.aside).then_some(MenuAct::Ask);
            ask.into_iter().chain(w.acts()).collect()
        })
    }

    pub fn panel(&self) -> Option<Seat> {
        // Until the shell has measured it, a usual size gives it a place to appear.
        let size = self.panel.unwrap_or(Size::new(360., 260.));
        self.play.with(|w| {
            let side = w.open.then(|| w.side_of_the_panel(size))?;
            let place = beside(w.size, &w.speaker(), size, side);
            let grip = grip(w.size, &w.speaker(), size, side);
            Some(Seat { at: place.at, outline: place.outline(size).to_svg(), grip })
        })
    }
}

fn read(words: &str) -> Words {
    Words::new(words).expect("one of the files in src/words/")
}

fn kind_of(play: &Play, id: Id) -> Option<Kind> {
    play.node(id, |n| n.kind)
}

/// Has her draw from these memes of the user. The papers that show others would change their pictures.
fn lay_out(play: &Play, memes: Vec<Size>) {
    if play.with(|w| w.memes == memes) {
        return;
    }
    let papers: Vec<Id> = play.with(|w| w.stage.iter().filter(|n| n.brought).map(|n| n.id).collect());
    papers.into_iter().for_each(|id| throw_away(play, id));
    play.with(|w| {
        w.memes = memes;
        w.pile.clear();
    });
}

fn throw_away(play: &Play, id: Id) {
    let held = play.with(|w| w.errand.as_ref().is_some_and(|e| e.held == Some(id)));
    if held || kind_of(play, id) == Some(Kind::Stick) {
        play.drop_everything();
    }
    play.remove(id);
}

fn pick_up(play: &Play, id: Id, at: Point) {
    let dragged = play.with(|w| {
        let held = w.errand.as_ref().and_then(|e| e.held);
        if let Some(node) = w.stage.get(id).filter(|_| held != Some(id)) {
            w.drag = Some(Drag::Thing { id, grip: at - node.at });
        }
        w.drag.is_some()
    });
    if dragged && kind_of(play, id) == Some(Kind::Duck) {
        pranks::jealous(play, id);
    }
}

enum Target {
    Answer(usize),
    Her,
    Thing(Hit),
}

impl World {
    fn her_box(&self) -> Rect {
        let top = self.g.at.y + if self.g.hanging { self.height() } else { 6. };
        Rect::from_origin_size((self.art_left() + 12., top), (self.width() - 24., self.height() - 6.))
    }

    pub(crate) fn answers(&self) -> impl Iterator<Item = Rect> {
        self.bubble.iter().flat_map(|bubble| bubble.buttons(seat(self.size, &self.speaker(), bubble.size).at))
    }

    fn whats_at(&self, at: Point) -> Option<Target> {
        let at = self.swayed().inverse() * at;
        if let Some(i) = self.answers().position(|rect| rect.contains(at)) {
            return Some(Target::Answer(i));
        }
        let front = self.stage.hit(at, false).map(Target::Thing);
        let her = || (!self.g.hidden && self.her_box().contains(at)).then_some(Target::Her);
        front.or_else(her).or_else(|| self.stage.hit(at, true).map(Target::Thing))
    }

    /// Takes everything along that would be left behind the edge of a smaller screen.
    fn resize(&mut self, size: Size) {
        let (was, home, frame) = (self.size, self.home(), self.frame());
        self.size = size;
        // Whoever is beyond an edge on some errand stays just as far beyond it.
        let along = |at: f64, room: f64, was: f64, now: f64| {
            if at < 0. {
                at
            } else if at > was - room {
                at + now - was
            } else {
                held(at, 0., now - room)
            }
        };
        let moved = |at: Point, thing: Size| {
            Point::new(along(at.x, thing.width, was.width, size.width), along(at.y, thing.height, was.height, size.height))
        };
        let (quiet, new_home) = (self.quiet(), self.home());
        for at in iter::once(&mut self.g.at).chain(&mut self.g.target) {
            *at = if quiet && at.distance(home) < 4. { new_home } else { moved(*at, frame) };
        }
        for node in self.stage.iter_mut().filter(|n| n.loose) {
            node.at = moved(node.at, node.size);
        }
    }

    /// Moves whatever is dragged. Says whether she has just been picked up.
    fn drag_to(&mut self, at: Point) -> bool {
        let frame = self.frame();
        match &mut self.drag {
            Some(Drag::Her { from, start, moved }) => {
                let way = at - *from;
                if !*moved && way.hypot() < 5. {
                    return false;
                }
                let first = !std::mem::replace(moved, true);
                let to = *start + way;
                self.g.at = kept(to, frame, self.size);
                if way.x.abs() > 2. {
                    self.g.dir = way.x.signum();
                }
                first
            }
            Some(Drag::Thing { id, grip }) => {
                let (to, screen) = (at - *grip, self.size);
                if let Some(node) = self.stage.get_mut(*id) {
                    node.at = kept(to, node.size, screen);
                }
                false
            }
            None => false,
        }
    }

    /// Brings her picture and what hangs on it up to date.
    fn show(&mut self) {
        self.show_her(self.dt * 1000.);
        if let Some(id) = self.errand.as_ref().and_then(|e| e.held) {
            self.hold(id);
        }
        let errand = self.errand.as_ref();
        let drags = errand.and_then(|e| e.drags).filter(|_| self.g.act == Act::Walk);
        let robs = errand.is_some_and(|e| e.pointer);
        for name in crate::sound::DRAGS {
            self.hum(name, if drags == Some(name) { 1. } else { 0. }, 0.08);
        }
        if self.real_pointer && robs {
            self.effects.push(Effect::SetPointer(self.beak()));
        }
        self.count_steps();
    }

    fn acts(&self) -> Vec<MenuAct> {
        let mut acts = vec![];
        if let Some(who) = self.who.filter(|_| !self.aside) {
            if !self.quiet() && !self.works() {
                acts.push(MenuAct::Meme);
                acts.extend(match who {
                    Helper::Goose => &[MenuAct::Note, MenuAct::Stick][..],
                    Helper::Booh => &[],
                    Helper::Raccoon => &[MenuAct::Stick],
                });
            }
            if !self.around().is_empty() {
                acts.push(MenuAct::Tidy);
            }
            if !self.works() {
                acts.extend(pranks::toys_of(who));
            }
            acts.extend([MenuAct::Quiet, MenuAct::Normal, MenuAct::Steroids]);
        }
        acts.extend([MenuAct::Sound, MenuAct::Settings]);
        if self.can_quit {
            acts.push(MenuAct::Quit);
        }
        acts
    }

    fn show_menu(&mut self, at: Point) {
        let Some(who) = self.who else { return };
        let acts = self.acts();
        let name = self.settings.name(who).to_owned();
        self.effects.push(Effect::Menu { at, name, acts });
    }

    // An answer gets longer while it is read, so its panel takes a place where it has room for that from the start.
    fn side_of_the_panel(&self, size: Size) -> Side {
        const LONG: Size = Size::new(560., 480.);
        let long = self.has_task().then(|| Size::new(size.width.max(LONG.width), size.height.max(LONG.height)));
        let sides = long.into_iter().chain([size]).find_map(|size| side(self.size, &self.speaker(), size));
        sides.unwrap_or(Side::Bottom)
    }

    // Beside the panel she looks at it.
    fn face_the_panel(&mut self, size: Size) {
        match self.side_of_the_panel(size) {
            Side::Left => self.g.dir = 1.,
            Side::Right => self.g.dir = -1.,
            _ => {}
        }
    }
}

fn pick(play: &Play, act: MenuAct) {
    match act {
        MenuAct::Ask => {
            if play.with(|w| w.open && w.answered_all()) {
                play.close_panel();
            }
            if play.with(|w| w.who.is_some() && !w.aside && !w.open) {
                play.open_panel();
                play.with(World::startle);
            }
        }
        MenuAct::Meme => pranks::play_with(play, |play| pranks::show(play, "meme")),
        MenuAct::Note => pranks::play_with(play, |play| pranks::show(play, "note")),
        MenuAct::Stick => pranks::play_with(play, pranks::throw_stick),
        MenuAct::Tidy => pranks::tidy_up(play),
        MenuAct::Crumbs => pranks::play_with(play, pranks::crumbs),
        MenuAct::Laser => pranks::play_with(play, pranks::laser),
        MenuAct::Ball => pranks::play_with(play, pranks::ball),
        MenuAct::Cage => pranks::play_with(play, pranks::cage),
        MenuAct::Quiet | MenuAct::Normal | MenuAct::Steroids => play.with(|w| {
            if let Some(mode) = act.mode().filter(|mode| *mode != w.settings.mode) {
                w.effects.push(Effect::Change(w.settings.with_mode(mode)));
            }
        }),
        MenuAct::Sound => play.with(|w| {
            let change = serde_json::json!({ "sound": !w.settings.sound });
            w.effects.push(Effect::Change(change));
        }),
        MenuAct::Settings => play.with(|w| w.effects.push(Effect::OpenSettings)),
        MenuAct::Quit => play.with(|w| w.effects.push(Effect::Quit)),
    }
}

fn poke(play: &Play, what: &str) {
    const TRY_MS: f64 = 20_000.;
    play.with(|w| w.tried = w.now + TRY_MS);
    if what == "done" {
        return play.with(World::chime);
    }
    if play.with(|w| w.who.is_none() || w.works()) {
        return;
    }
    if play.with(|w| w.open) {
        play.close_panel();
    }
    match what {
        "honk" => play.with(World::honk),
        "remind" => {
            let (title, start) = play.with(|w| (w.text("demoEvent"), w.moment.unix + w.settings.lead * 60_000.));
            reminders::remind(play, title, start);
        }
        _ => {
            if let Some(id) = what.strip_prefix("prank:") {
                play.drop_everything();
                pranks::show(play, id);
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use kurbo::{BezPath, Stroke};
    use peniko::{Brush, Color};
    use serde_json::{Value, json};

    use super::*;
    use crate::canvas::{Block, Font, Ink, Picture, Tint};
    use crate::shell::{Brain, Cue, Exchange, Feed, Letter, Notice, PanelAct, PanelView, Parcel, Round, Shot, Wish};

    /// Every letter is half as wide as it is high.
    struct Ruler;

    impl Typesetter for Ruler {
        fn measure(&mut self, text: &str, font: Font, width: f64, _: bool) -> Size {
            let room = (width / font.size * 2.).max(1.) as usize;
            let lines: Vec<usize> = text.lines().map(|line| line.chars().count()).collect();
            let rows: usize = lines.iter().map(|n| n.div_ceil(room).max(1)).sum();
            let widest = lines.iter().map(|n| (*n).min(room)).max().unwrap_or(0);
            Size::new(widest as f64 * font.size / 2., rows as f64 * font.size * font.lead)
        }
    }

    #[derive(Default)]
    pub(crate) struct Paper {
        pub open: usize,
        pub strokes: usize,
        /// How many pieces the longest line had.
        pub longest: usize,
        pub glows: usize,
        pub mirrored: usize,
        /// Every text and its corner within the group it is in.
        pub texts: Vec<(String, Point)>,
    }

    impl Canvas for Paper {
        fn begin(&mut self, group: Group) {
            self.glows += usize::from(matches!(group, Group::Glow));
            self.mirrored += usize::from(matches!(group, Group::Move(turn) if turn.determinant() < 0.));
            self.open += 1;
        }
        fn end(&mut self) {
            self.open = self.open.checked_sub(1).expect("a group to end");
        }
        fn fill(&mut self, _: &BezPath, _: &Brush) {
            self.strokes += 1;
        }
        fn stroke(&mut self, path: &BezPath, _: &Brush, _: &Stroke) {
            self.strokes += 1;
            self.longest = self.longest.max(path.elements().len());
        }
        fn shadow(&mut self, _: Rect, _: f64, _: f64, _: Color) {}
        fn picture(&mut self, _: &Picture, _: Rect, _: Rect, _: Tint) {
            self.strokes += 1;
        }
        fn text(&mut self, text: &Block, at: Point, _: &Ink) {
            self.strokes += 1;
            self.texts.push((text.text.clone(), at));
        }
    }

    pub(crate) fn settings(change: Value) -> Settings {
        let mut all = json!({ "helper": "goose", "night": false, "steps": false });
        all.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
        serde_json::from_value(all).unwrap()
    }

    pub(crate) fn goose(change: Value) -> Goose {
        goose_with(change, HashMap::new())
    }

    pub(crate) fn goose_with(change: Value, memory: HashMap<String, String>) -> Goose {
        Goose::new(Start {
            size: Size::new(1920., 1080.),
            settings: settings(change),
            words: include_str!("../../../src/words/en.json").into(),
            moment: Moment { unix: 1e12, midnight: 1e12 - 43_200_000., minute: 720, weekday: 3, month: 3, day: 14, idle: None },
            memory,
            letters: Box::new(Ruler),
            real_pointer: true,
            moves_windows: true,
            copies_screen: true,
            can_quit: true,
            demo: true,
            seed: 7,
        })
    }

    /// Lets time pass until `done` finds what it is looking for, for two minutes at most.
    pub(crate) fn until(goose: &mut Goose, mut done: impl FnMut(&Goose, &[Effect]) -> bool) -> bool {
        (0..7500).any(|_| {
            let effects = goose.step(16.);
            for effect in &effects {
                match effect {
                    Effect::AskFront => goose.input(Input::Front(None)),
                    Effect::AskScreenshot => goose.input(Input::Screenshot(false)),
                    _ => {}
                }
            }
            done(goose, &effects)
        })
    }

    pub(crate) fn click(goose: &mut Goose, at: Point) {
        goose.input(Input::Press(at));
        goose.input(Input::Release(at));
    }

    pub(crate) fn middle(goose: &Goose) -> Point {
        goose.play.with(|w| w.her_box().center())
    }

    pub(crate) fn shown(effects: &[Effect]) -> Option<&PanelView> {
        effects.iter().rev().find_map(|e| if let Effect::Panel(view) = e { view.as_deref() } else { None })
    }

    fn send(text: &str) -> PanelAct {
        PanelAct::Send(Wish { text: text.into(), ..Wish::default() })
    }

    fn remembered(effects: &[Effect]) -> Option<&Exchange> {
        effects.iter().find_map(|e| if let Effect::Remember(exchange) = e { Some(exchange) } else { None })
    }

    #[test]
    fn the_theme_from_the_settings_beats_that_of_the_system() {
        let dark = |theme: &str, system| {
            let mut goose = goose(json!({ "theme": theme }));
            goose.input(Input::Dark(system));
            goose.play.with(|w| w.is_dark())
        };
        assert!(dark("system", true) && !dark("system", false));
        assert!(dark("dark", false) && !dark("light", true));
    }

    #[test]
    fn nobody_is_there_without_a_helper() {
        let mut goose = goose(json!({ "helper": null }));
        goose.step(16.);
        let mut paper = Paper::default();
        goose.draw(&mut paper);
        assert_eq!((paper.strokes, goose.reach().len()), (0, 0));
    }

    #[test]
    fn a_click_on_her_opens_the_panel_and_another_one_closes_it() {
        let mut goose = goose(json!({}));
        let at = middle(&goose);
        click(&mut goose, at);
        assert_eq!(shown(&goose.step(16.)).map(|view| view.phase), Some("ask"));
        assert!(goose.panel().is_some());
        let at = middle(&goose);
        click(&mut goose, at);
        assert!(goose.step(16.).contains(&Effect::Panel(None)));
        assert!(goose.panel().is_none());
    }

    #[test]
    fn the_menu_has_her_toys_and_the_panel_makes_way_for_them() {
        let mut goose = goose(json!({ "helper": "booh" }));
        let at = middle(&goose);
        click(&mut goose, at);
        goose.step(16.);
        goose.input(Input::RightClick(at));
        let effects = goose.step(16.);
        let acts = effects.iter().find_map(|e| if let Effect::Menu { acts, .. } = e { Some(acts) } else { None }).unwrap();
        assert!(acts.contains(&MenuAct::Laser) && !acts.contains(&MenuAct::Crumbs));
        goose.input(Input::Menu(MenuAct::Laser));
        assert!(goose.panel().is_none());
        assert!(goose.play.with(|w| w.errand.is_some()));
    }

    #[test]
    fn the_menu_changes_her_mode_and_picking_the_one_she_is_in_does_nothing() {
        let mut goose = goose(json!({ "mode": "normal" }));
        assert!([MenuAct::Quiet, MenuAct::Normal, MenuAct::Steroids].iter().all(|act| goose.acts().contains(act)));
        let change = |goose: &mut Goose, act| {
            goose.input(Input::Menu(act));
            goose.step(16.).into_iter().find_map(|e| if let Effect::Change(change) = e { Some(change) } else { None })
        };
        assert_eq!(change(&mut goose, MenuAct::Normal), None);
        assert_eq!(change(&mut goose, MenuAct::Steroids), Some(json!({ "mode": "steroids" })));
        assert_eq!(change(&mut goose, MenuAct::Quiet), Some(json!({ "mode": "quiet", "pranks": {}, "loud": {} })));
    }

    #[test]
    fn a_toy_does_not_cost_a_task_that_runs() {
        let mut goose = goose(json!({}));
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(send("Write a shopping list")));
        assert!(!goose.acts().contains(&MenuAct::Ball));
        goose.input(Input::Menu(MenuAct::Ball));
        assert!(until(&mut goose, |_, effects| shown(effects).is_some_and(|view| view.confirm.is_some())));
    }

    #[test]
    fn the_tray_opens_the_panel_and_offers_what_the_menu_does() {
        let mut goose = goose(json!({}));
        let acts = goose.acts();
        assert_eq!((acts.first(), acts.last()), (Some(&MenuAct::Ask), Some(&MenuAct::Quit)));
        assert!(acts.contains(&MenuAct::Crumbs));
        goose.input(Input::Menu(MenuAct::Ask));
        assert_eq!(shown(&goose.step(16.)).map(|view| view.phase), Some("ask"));
    }

    #[test]
    fn the_tray_keeps_to_the_program_while_nobody_is_on_the_screen() {
        let bare = [MenuAct::Sound, MenuAct::Settings, MenuAct::Quit];
        assert_eq!(goose(json!({ "helper": null })).acts(), bare);
        let mut goose = goose(json!({}));
        goose.input(Input::FullScreen(true));
        assert_eq!(goose.acts(), bare);
    }

    #[test]
    fn in_the_quiet_corner_they_look_at_the_middle_of_the_screen() {
        // The picture Sir Booh stands in looks the other way than hers.
        for (helper, dir) in [("goose", -1.), ("booh", 1.)] {
            let mut goose = goose(json!({ "helper": helper, "mode": "quiet", "pranks": { "chase": false } }));
            let home = |goose: &Goose| goose.play.with(|w| w.g.at.distance(w.home()) < 4. && w.g.target.is_none());
            assert!(until(&mut goose, |goose, _| home(goose)));
            assert_eq!(goose.play.with(|w| w.g.dir), dir, "{helper}");
        }
    }

    #[test]
    fn in_quiet_mode_a_question_comes_from_the_corner() {
        for (helper, dir) in [("goose", -1.), ("booh", 1.)] {
            let mut goose = goose(json!({ "helper": helper, "mode": "quiet" }));
            goose.input(Input::Poke("remind".into()));
            let asks = |goose: &Goose| goose.play.with(|w| w.answers().next().is_some() && w.g.arrived);
            assert!(until(&mut goose, |goose, _| asks(goose)));
            assert!(goose.play.with(|w| w.g.at.distance(w.home())) < 4., "{helper}");
            assert_eq!(goose.play.with(|w| w.g.dir), dir, "{helper}");
        }
    }

    pub(crate) fn clips(effects: &[Effect]) -> Vec<&str> {
        effects.iter().filter_map(|e| if let Effect::Sound(Cue::Clip { name, .. }) = e { Some(name.as_str()) } else { None }).collect()
    }

    fn answer() -> Notice {
        let letter = Letter { text: "# Is it done?\n\nYes.".into(), reply: "https://example.com/reply/7".into() };
        Notice { id: "7".into(), title: "An answer".into(), letter: Some(letter), ..Notice::default() }
    }

    pub(crate) fn letter(goose: &mut Goose) {
        let feed = |notices| Input::Feeds(vec![Feed { id: 4.into(), source: "Board".into(), notices, again: 0. }]);
        goose.input(feed(vec![]));
        goose.input(feed(vec![answer()]));
        goose.input(Input::Clock(Moment { unix: 1e12, minute: 720, ..Moment::default() }));
        let effects = goose.step(16.);
        assert_eq!(shown(&effects).expect("a panel without a click").phase, "letter");
        assert_eq!(clips(&effects), ["done-drop"]);
    }

    fn letter_reader() -> Goose {
        goose(json!({ "mode": "quiet", "doneSound": "drop", "feeds": [{ "id": 4, "client": "feed" }] }))
    }

    #[test]
    fn a_letter_opens_by_itself_and_the_word_back_goes_to_its_feed() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        let effects = goose.step(16.);
        let reply = Effect::Reply {
            id: 1,
            feed: json!({ "id": 4, "client": "feed" }),
            to: "https://example.com/reply/7".into(),
            note: "Good".into(),
        };
        assert!(effects.contains(&reply));
        assert_eq!(shown(&effects).unwrap().letter.as_ref().unwrap().state, "sending");
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        assert!(!goose.step(16.).contains(&reply));
        goose.input(Input::Replied(1, true));
        assert!(goose.panel().is_none());
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_none()));
    }

    #[test]
    fn a_letter_taken_back_by_its_feed_closes_for_good() {
        let mut goose = letter_reader();
        letter(&mut goose);
        let feed = |notices| Input::Feeds(vec![Feed { id: 4.into(), source: "Board".into(), notices, again: 0. }]);
        goose.input(Input::Feeds(vec![]));
        assert!(goose.panel().is_some());
        goose.input(feed(vec![]));
        assert!(goose.panel().is_none());
        goose.input(feed(vec![answer()]));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_none()));
    }

    #[test]
    fn a_letter_somebody_is_answering_stays_open_when_its_feed_drops_it() {
        for act in [PanelAct::Writes { on: true }, PanelAct::Read { note: "Good".into() }] {
            let mut goose = letter_reader();
            letter(&mut goose);
            goose.input(Input::Panel(act));
            goose.input(Input::Feeds(vec![Feed { id: 4.into(), source: "Board".into(), notices: vec![], again: 0. }]));
            assert!(goose.panel().is_some());
        }
    }

    #[test]
    fn a_word_back_that_did_not_arrive_can_be_sent_again() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: String::new() }));
        goose.input(Input::Replied(1, false));
        let effects = goose.step(16.);
        assert_eq!(shown(&effects).unwrap().letter.as_ref().unwrap().state, "failed");
        goose.input(Input::Panel(PanelAct::Read { note: String::new() }));
        assert!(goose.step(16.).iter().any(|e| matches!(e, Effect::Reply { .. })));
    }

    /// Another letter from the same feed, a minute later.
    fn next_letter(goose: &mut Goose) {
        let letter = Letter { text: "Well?".into(), reply: "https://example.com/reply/8".into() };
        let notice = Notice { id: "8".into(), title: "A question".into(), letter: Some(letter), ..Notice::default() };
        goose.input(Input::Feeds(vec![Feed { id: 4.into(), source: "Board".into(), notices: vec![notice], again: 0. }]));
        goose.input(Input::Clock(Moment { unix: 1e12 + 60_000., minute: 721, ..Moment::default() }));
        assert_eq!(shown(&goose.step(16.)).unwrap().letter.as_ref().unwrap().title, "A question");
    }

    fn state(goose: &mut Goose) -> &'static str {
        goose.play.with(World::show_panel);
        shown(&goose.step(16.)).unwrap().letter.as_ref().unwrap().state
    }

    #[test]
    fn a_word_back_counts_even_if_its_letter_was_closed_before_it_arrived() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        goose.input(Input::Panel(PanelAct::Close));
        goose.input(Input::Replied(1, true));
        assert_eq!(remembered(&goose.step(16.)).unwrap().note, "Good");
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_none()));
    }

    #[test]
    fn a_letter_comes_back_if_its_word_did_not_arrive_after_all() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        goose.input(Input::Panel(PanelAct::Close));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_none()));
        goose.input(Input::Replied(1, false));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_some()));
    }

    #[test]
    fn every_word_back_belongs_to_its_own_letter() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        goose.input(Input::Panel(PanelAct::Close));
        next_letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Fine".into() }));
        goose.input(Input::Replied(1, true));
        let effects = goose.step(16.);
        let Exchange { prompt, note, .. } = remembered(&effects).unwrap();
        assert_eq!((&prompt[..], &note[..]), ("An answer", "Good"));
        assert_eq!(state(&mut goose), "sending");
        goose.input(Input::Replied(2, false));
        assert_eq!(state(&mut goose), "failed");
    }

    #[test]
    fn a_letter_whose_feed_is_gone_cannot_be_answered_and_stays_away() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "quiet" })))));
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        assert_eq!(state(&mut goose), "failed");
        goose.input(Input::Panel(PanelAct::Close));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_none()));
    }

    #[test]
    fn a_letter_that_was_only_put_away_comes_back() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Close));
        assert!(goose.panel().is_none());
        assert!(goose.play.with(|w| w.news.next(w.moment.unix).is_none()));
        assert!(goose.play.with(|w| w.news.next(w.moment.unix + 600_000.).is_some()));
    }

    #[test]
    fn news_sound_the_way_the_settings_say() {
        let heard = |sound: &str| {
            let mut goose = goose(json!({ "mode": "quiet", "doneSound": sound, "feeds": [{ "id": 4, "client": "feed" }] }));
            let feed = |notices| Input::Feeds(vec![Feed { id: 4.into(), source: "Pond".into(), notices, again: 0. }]);
            goose.input(feed(vec![]));
            goose.input(feed(vec![Notice { id: "7".into(), title: "Bread".into(), ..Notice::default() }]));
            goose.input(Input::Clock(Moment { unix: 1e12, minute: 720, ..Moment::default() }));
            clips(&goose.step(16.)).into_iter().map(String::from).collect::<Vec<_>>()
        };
        assert_eq!(heard("wood"), ["done-wood"]);
        assert!(heard("none").is_empty());
    }

    #[test]
    fn a_finished_task_sounds_the_way_the_settings_say() {
        let heard = |sound: &str| {
            let mut goose = goose(json!({ "doneSound": sound, "night": false }));
            goose.input(Input::Poke("done".into()));
            let clip = |e| if let Effect::Sound(Cue::Clip { name, .. }) = e { Some(name) } else { None };
            goose.step(16.).into_iter().find_map(clip)
        };
        assert_eq!((heard("wood").as_deref(), heard("none")), (Some("done-wood"), None));
    }

    #[test]
    fn she_can_be_carried_somewhere_else() {
        let mut goose = goose(json!({}));
        let from = middle(&goose);
        goose.input(Input::Press(from));
        goose.input(Input::Pointer(from + Vec2::new(400., -300.), Look::Arrow));
        goose.input(Input::Release(from + Vec2::new(400., -300.)));
        assert!(middle(&goose).distance(from + Vec2::new(400., -300.)) < 1.);
        assert!(goose.panel().is_none());
    }

    #[test]
    fn she_fetches_a_note_from_outside_and_drops_it_when_she_is_picked_up() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("prank:note".into()));
        let held = |goose: &Goose| goose.play.with(|w| w.errand.as_ref().and_then(|e| e.held));
        assert!(until(&mut goose, |goose, _| held(goose).is_some()));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.her_box().x0 > 60.)));
        let at = middle(&goose);
        goose.input(Input::Press(at));
        goose.input(Input::Pointer(at + Vec2::new(50., 0.), Look::Arrow));
        assert_eq!(held(&goose), None);
        assert!(goose.play.with(|w| w.stage.iter().any(|n| n.kind == Kind::Scrap)));
    }

    #[test]
    fn tidying_up_wipes_off_her_footprints() {
        let mut goose = goose(json!({}));
        let prints = |goose: &Goose| goose.play.with(|w| w.stage.count(Kind::Print));
        goose.input(Input::Poke("prank:mud".into()));
        assert!(until(&mut goose, |goose, _| prints(goose) > 3));
        goose.input(Input::Menu(MenuAct::Tidy));
        assert_eq!(prints(&goose), 0);
    }

    #[test]
    fn a_task_of_the_demo_waits_for_a_yes() {
        let mut goose = goose(json!({}));
        let at = middle(&goose);
        click(&mut goose, at);
        goose.input(Input::Panel(send("Write a shopping list")));
        assert!(until(&mut goose, |_, effects| shown(effects).is_some_and(|view| view.confirm.is_some())));
        goose.input(Input::Panel(PanelAct::Allow));
        let mut result = String::new();
        assert!(until(&mut goose, |_, effects| {
            let done = shown(effects).filter(|view| view.phase == "done");
            result = done.map(|view| view.result.clone()).unwrap_or_default();
            done.is_some()
        }));
        assert_eq!(result, goose.play.with(|w| w.text("demoText.shoppingDone")));
    }

    #[test]
    fn a_text_during_a_question_of_the_demo_ends_it_and_plays_next() {
        let mut goose = goose(json!({}));
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(send("Write a shopping list")));
        assert!(until(&mut goose, |_, effects| shown(effects).is_some_and(|view| view.confirm.is_some())));
        goose.input(Input::Panel(send("What is in the folder?")));
        let view = shown(&goose.step(16.)).cloned().unwrap();
        assert_eq!((view.confirm, view.next.map(|next| next.prompt)), (None, Some("What is in the folder?".into())));
        assert!(until(&mut goose, |_, effects| {
            shown(effects).is_some_and(|view| view.phase == "done" && view.prompt == "What is in the folder?")
        }));
    }

    #[test]
    fn the_panel_keeps_its_place_while_an_answer_grows() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.g.at = Point::new(900., 420.));
        goose.input(Input::Menu(MenuAct::Ask));
        let left = |goose: &mut Goose, height: f64| {
            goose.input(Input::PanelSize(Size::new(420. + height / 4., height)));
            goose.panel().unwrap().at.x
        };
        let above = left(&mut goose, 200.);
        goose.input(Input::Panel(send("Write a shopping list")));
        let beside = [200., 300., 450.].map(|height| left(&mut goose, height));
        assert!(beside[0] > above + 40., "{above} {beside:?}");
        assert_eq!(beside, [beside[0]; 3]);
        goose.play.with(|w| w.news(crate::shell::Brain::Done(json!({ "text": "Bread" }))));
        assert_eq!(left(&mut goose, 240.), beside[0]);
    }

    #[test]
    fn a_picture_is_a_task_without_a_word_and_the_panel_shows_it_small() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        goose.step(16.);
        goose.input(Input::Panel(send(" ")));
        assert_eq!(goose.step(16.).iter().filter(|e| matches!(e, Effect::Panel(_))).count(), 0);
        let shot = Shot { url: "data:image/png;base64,bGFyZ2U=".into(), small: "data:image/jpeg;base64,c21hbGw=".into() };
        goose.input(Input::Panel(PanelAct::Send(Wish { pictures: vec![shot.clone()], ..Wish::default() })));
        let effects = goose.step(16.);
        assert!(effects.contains(&Effect::Task { id: 1, prompt: String::new(), pictures: vec![shot.url], before: vec![], files: vec![] }));
        assert_eq!(shown(&effects).unwrap().pictures, [shot.small]);
    }

    fn parcel(name: &str) -> Parcel {
        Parcel { name: name.into(), kind: "text/plain".into(), data: "SG9uaw==".into() }
    }

    #[test]
    fn a_file_is_a_task_without_a_word_and_later_rounds_know_its_name() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(PanelAct::Send(Wish { files: vec![parcel("pond.txt")], ..Wish::default() })));
        let effects = goose.step(16.);
        let task = Effect::Task { id: 1, prompt: String::new(), pictures: vec![], before: vec![], files: vec![parcel("pond.txt")] };
        assert!(effects.contains(&task));
        assert_eq!(shown(&effects).unwrap().files, ["pond.txt"]);
        hear(&mut goose, Brain::Done(json!({ "text": "Deep." })));
        goose.input(Input::Panel(send("How deep?")));
        let effects = goose.step(16.);
        assert_eq!(shown(&effects).unwrap().earlier[0].files, ["pond.txt"]);
        let round = Round { files: vec!["pond.txt".into()], answer: "Deep.".into(), ..Round::default() };
        let knows = |e: &Effect| matches!(e, Effect::Task { before, files, .. } if before[..] == [round.clone()] && files.is_empty());
        assert!(effects.iter().any(knows));
    }

    /// News of the task she is at.
    fn hear(goose: &mut Goose, news: Brain) {
        let task = goose.play.with(|w| w.round()).expect("a task at work");
        goose.input(Input::Brain(task, news));
    }

    /// A goose with a brain, right after it answered "Is it raining?" with "Yes."
    fn answered() -> Goose {
        let mut goose = goose(json!({ "brains": [{ "id": 1, "client": "codex" }], "brain": 1 }));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(send("Is it raining?")));
        hear(&mut goose, Brain::Done(json!({ "text": "Yes." })));
        goose.step(16.);
        goose
    }

    fn tasks(effects: &[Effect]) -> Vec<(&str, Vec<(&str, &str)>)> {
        effects
            .iter()
            .filter_map(|e| {
                let Effect::Task { prompt, before, .. } = e else { return None };
                Some((&prompt[..], before.iter().map(|round| (&round.prompt[..], &round.answer[..])).collect()))
            })
            .collect()
    }

    #[test]
    fn an_answer_to_her_takes_along_what_was_said_before() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        let effects = goose.step(16.);
        assert_eq!(tasks(&effects), [("And tomorrow?", vec![("Is it raining?", "Yes.")])]);
        let view = shown(&effects).unwrap();
        assert_eq!((view.phase, &view.earlier[0].prompt[..], &view.earlier[0].answer[..]), ("work", "Is it raining?", "Yes."));
        hear(&mut goose, Brain::Done(json!({ "text": "No." })));
        goose.step(16.);
        goose.input(Input::Panel(send("Good")));
        assert_eq!(tasks(&goose.step(16.)), [("Good", vec![("Is it raining?", "Yes."), ("And tomorrow?", "No.")])]);
    }

    #[test]
    fn a_new_task_starts_without_the_old_talk() {
        let mut goose = answered();
        goose.input(Input::Panel(PanelAct::New));
        goose.input(Input::Panel(send("Tidy up")));
        assert_eq!(tasks(&goose.step(16.)), [("Tidy up", vec![])]);
    }

    /// Sends an answer to one message out of the history, the way the panel does.
    fn refer(goose: &mut Goose, about: Value, text: &str) -> Vec<Effect> {
        let act = json!({ "act": "send", "text": text, "about": about });
        goose.input(Input::Panel(serde_json::from_value(act).unwrap()));
        goose.step(16.)
    }

    #[test]
    fn an_answer_to_a_message_tells_the_brain_which_one_it_means_and_who_wrote_it() {
        for (about, told) in [
            (json!({ "from": "Board", "text": "Pond\n\nIt froze." }), "The user answers this message from Board:\n> Pond\n> \n> It froze."),
            (json!({ "text": "It froze." }), "The user answers what you said here:\n> It froze."),
            (json!({ "own": true, "text": "It froze." }), "The user comes back to their own words:\n> It froze."),
        ] {
            let mut goose = answered();
            goose.input(Input::Panel(PanelAct::New));
            assert_eq!(tasks(&refer(&mut goose, about, "Since when?")), [(&format!("{told}\n\nSince when?")[..], vec![])]);
        }
    }

    #[test]
    fn a_very_long_message_is_cut_where_the_brain_is_told_of_it() {
        let mut goose = answered();
        goose.input(Input::Panel(PanelAct::New));
        let effects = refer(&mut goose, json!({ "text": "ä".repeat(9000) }), "Why?");
        let prompt = tasks(&effects)[0].0;
        assert!(prompt.ends_with("ä…\n\nWhy?"));
        assert_eq!(prompt.matches('ä').count(), 2000);
    }

    #[test]
    fn the_message_that_was_answered_stays_with_the_answer() {
        let about = json!({ "from": null, "own": false, "text": "Behind the shed." });
        let of = |view: &PanelView| serde_json::to_value(view).unwrap();
        let mut goose = answered();
        goose.input(Input::Panel(PanelAct::New));
        let view = of(shown(&refer(&mut goose, about.clone(), "Which one?")).unwrap());
        assert_eq!((&view["about"], &view["prompt"]), (&about, &json!("Which one?")));
        hear(&mut goose, Brain::Done(json!({ "text": "The red one." })));
        let kept = serde_json::to_value(remembered(&goose.step(16.)).unwrap()).unwrap();
        assert_eq!((&kept["about"], &kept["prompt"]), (&about, &json!("Which one?")));

        let told = "The user answers what you said here:\n> Behind the shed.\n\nWhich one?";
        goose.input(Input::Panel(send("Thanks")));
        let effects = goose.step(16.);
        assert_eq!(tasks(&effects), [("Thanks", vec![(told, "The red one.")])]);
        let view = of(shown(&effects).unwrap());
        assert_eq!((&view["about"], &view["earlier"][0]["about"]), (&Value::Null, &about));
        hear(&mut goose, Brain::Done(json!({ "text": "Honk." })));

        goose.input(Input::Panel(PanelAct::New));
        let act = json!({ "act": "resume", "talk": 1, "rounds": [kept] });
        goose.input(Input::Panel(serde_json::from_value(act).unwrap()));
        assert_eq!(of(shown(&goose.step(16.)).unwrap())["about"], about);
        goose.input(Input::Panel(send("And now?")));
        assert_eq!(tasks(&goose.step(16.)), [("And now?", vec![(told, "The red one.")])]);
    }

    #[test]
    fn an_answer_to_a_message_waits_for_the_password_together_with_it() {
        let mut goose = answered();
        refer(&mut goose, json!({ "text": "Yes." }), "Really?");
        hear(&mut goose, Brain::Locked);
        goose.step(16.);
        goose.input(Input::Panel(PanelAct::Password { text: "sesame".into() }));
        assert_eq!(tasks(&goose.step(16.))[0].0, "The user answers what you said here:\n> Yes.\n\nReally?");
    }

    #[test]
    fn answers_to_messages_wait_while_she_works_and_keep_what_they_mean() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        goose.step(16.);
        let next = |effects: &[Effect]| serde_json::to_value(&shown(effects).unwrap().next).unwrap();
        let waits = next(&refer(&mut goose, json!({ "text": "Yes." }), "Really?"));
        assert_eq!((&waits["about"]["text"], &waits["prompt"]), (&json!("Yes."), &json!("Really?")));
        let waits = next(&refer(&mut goose, json!({ "own": true, "text": "Is it raining?" }), "I mean now"));
        assert_eq!((&waits["about"]["text"], &waits["prompt"]), (&json!("Yes."), &json!("Really?\n\n> Is it raining?\n\nI mean now")));
        hear(&mut goose, Brain::Done(json!({ "text": "No." })));
        let told = "The user answers what you said here:\n> Yes.\n\nReally?\n\n> Is it raining?\n\nI mean now";
        assert_eq!(tasks(&goose.step(16.))[0].0, told);
    }

    #[test]
    fn an_answer_to_a_message_turns_a_question_down_and_follows_after_the_task() {
        let mut goose = answered();
        goose.input(Input::Panel(send("Tidy up")));
        hear(&mut goose, Brain::Confirm("7".into(), json!({ "title": "Delete" })));
        goose.step(16.);
        let effects = refer(&mut goose, json!({ "text": "Yes." }), "Really?");
        assert!(effects.contains(&Effect::Answer { id: "7".into(), ok: false, instead: None }));
        assert_eq!(serde_json::to_value(&shown(&effects).unwrap().next).unwrap()["about"]["text"], "Yes.");
    }

    /// Has an old talk brought back, the way the panel asks for it.
    fn resume(goose: &mut Goose) -> Vec<Effect> {
        let rounds = json!([
            { "at": 2, "prompt": "Where is the pond?", "pictures": ["small"], "answer": "Behind the shed." },
            { "at": 5, "talk": 1, "from": null, "prompt": "How deep is it?", "pictures": [], "files": ["depth.csv"], "answer": "Knee-deep.", "failed": false, "note": "" },
        ]);
        let act = json!({ "act": "resume", "talk": 1, "rounds": rounds });
        goose.input(Input::Panel(serde_json::from_value(act).unwrap()));
        goose.step(16.)
    }

    #[test]
    fn an_old_talk_comes_back_with_its_last_answer_and_goes_on_from_there() {
        let mut goose = answered();
        let effects = resume(&mut goose);
        assert!(remembered(&effects).is_none());
        let view = shown(&effects).unwrap();
        assert_eq!((view.phase, view.talk, &view.prompt[..], &view.result[..]), ("done", Some(1.), "How deep is it?", "Knee-deep."));
        assert_eq!((view.earlier.len(), &view.earlier[0].answer[..], &view.earlier[0].pictures[0][..]), (1, "Behind the shed.", "small"));
        assert_eq!(view.files, ["depth.csv"]);
        goose.input(Input::Panel(send("And how cold?")));
        let before = vec![("Where is the pond?", "Behind the shed."), ("How deep is it?", "Knee-deep.")];
        assert_eq!(tasks(&goose.step(16.)), [("And how cold?", before)]);
        hear(&mut goose, Brain::Done(json!({ "text": "Very." })));
        assert_eq!(remembered(&goose.step(16.)).unwrap().talk, Some(1.));
    }

    #[test]
    fn an_old_talk_waits_while_she_works() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        hear(&mut goose, Brain::Confirm("7".into(), json!({ "title": "Look" })));
        goose.step(16.);
        assert_eq!(resume(&mut goose), []);
        assert!(goose.play.with(|w| w.works()));
        hear(&mut goose, Brain::Done(json!({ "text": "No." })));
        assert_eq!(shown(&goose.step(16.)).unwrap().prompt, "And tomorrow?");
    }

    #[test]
    fn every_round_of_a_talk_is_remembered_under_the_same_number() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        let mut talk = |unix: f64, text: &str| {
            goose.input(Input::Time(Moment { unix, ..Moment::default() }));
            if text == "Tidy up" {
                goose.input(Input::Panel(PanelAct::New));
            }
            goose.input(Input::Panel(send(text)));
            hear(&mut goose, Brain::Done(json!({ "text": "Yes." })));
            remembered(&goose.step(16.)).unwrap().talk.unwrap()
        };
        let first = talk(1e12, "Is it raining?");
        assert_eq!(talk(2e12, "And tomorrow?"), first);
        assert_ne!(talk(3e12, "Tidy up"), first);
    }

    #[test]
    fn what_is_said_while_she_works_follows_as_soon_as_she_is_done() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        goose.step(16.);
        goose.input(Input::Panel(send("In Ulm")));
        goose.input(Input::Panel(send("Around noon")));
        let effects = goose.step(16.);
        assert_eq!(tasks(&effects), []);
        assert_eq!(shown(&effects).unwrap().next.as_ref().unwrap().prompt, "In Ulm\nAround noon");
        hear(&mut goose, Brain::Done(json!({ "text": "No." })));
        let effects = goose.step(16.);
        assert_eq!(tasks(&effects), [("In Ulm\nAround noon", vec![("Is it raining?", "Yes."), ("And tomorrow?", "No.")])]);
        let view = shown(&effects).unwrap();
        assert_eq!((view.phase, &view.next), ("work", &None));
        assert_eq!(remembered(&effects).unwrap().answer, "No.");
    }

    #[test]
    fn what_a_stopped_task_still_says_does_not_count_for_the_next_one() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        goose.input(Input::Panel(send("In Ulm")));
        let old = goose.play.with(|w| w.round()).unwrap();
        goose.input(Input::Panel(PanelAct::Stop));
        goose.input(Input::Brain(old, Brain::Say("It".into())));
        goose.input(Input::Brain(old, Brain::Done(json!({ "text": "It rains." }))));
        let effects = goose.step(16.);
        let view = shown(&effects).unwrap();
        assert_eq!((view.phase, &view.prompt[..], view.log.len()), ("work", "In Ulm", 0));
    }

    #[test]
    fn a_word_during_the_password_is_not_lost() {
        let mut goose = answered();
        goose.input(Input::Panel(send("And tomorrow?")));
        goose.input(Input::Panel(send("In Ulm")));
        hear(&mut goose, Brain::Locked);
        goose.step(16.);
        goose.input(Input::Panel(PanelAct::Password { text: "sesame".into() }));
        let effects = goose.step(16.);
        assert_eq!(tasks(&effects), [("And tomorrow?", vec![("Is it raining?", "Yes.")])]);
        assert_eq!(shown(&effects).unwrap().next.as_ref().unwrap().prompt, "In Ulm");
    }

    #[test]
    fn without_a_task_she_asks_for_the_password_once_and_again_if_it_was_wrong() {
        let mut goose = goose(json!({}));
        goose.input(Input::Locked);
        let effects = goose.step(16.);
        let view = shown(&effects).unwrap();
        assert_eq!((view.phase, view.wrong_password), ("lock", false));
        goose.input(Input::Panel(PanelAct::Password { text: "bread".into() }));
        assert!(goose.step(16.).contains(&Effect::Password("bread".into())));
        assert!(!goose.play.with(|w| w.open));
        goose.input(Input::Locked);
        assert!(shown(&goose.step(16.)).unwrap().wrong_password);
        goose.input(Input::Panel(PanelAct::Close));
        goose.input(Input::Locked);
        assert!(!goose.play.with(|w| w.open));
    }

    #[test]
    fn an_answer_somebody_is_writing_keeps_the_panel_open() {
        let mut goose = answered();
        goose.input(Input::Panel(PanelAct::Writes { on: true }));
        goose.input(Input::Menu(MenuAct::Ask));
        assert!(shown(&goose.step(16.)).is_none());
        goose.input(Input::Panel(PanelAct::Writes { on: false }));
        goose.input(Input::Menu(MenuAct::Ask));
        assert_eq!(shown(&goose.step(16.)).unwrap().phase, "ask");
    }

    #[test]
    fn a_picture_and_a_file_wait_for_the_password_with_their_task() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        let pictures = vec![Shot { url: "data:image/png;base64,bGFyZ2U=".into(), small: String::new() }];
        let files = vec![parcel("deep.txt")];
        goose.input(Input::Panel(PanelAct::Send(Wish { text: "What is this?".into(), pictures, files: files.clone(), ..Wish::default() })));
        hear(&mut goose, Brain::Locked);
        goose.step(16.);
        goose.input(Input::Panel(PanelAct::Password { text: "sesame".into() }));
        let pictures = vec!["data:image/png;base64,bGFyZ2U=".into()];
        let again = Effect::Task { id: 2, prompt: "What is this?".into(), pictures, before: vec![], files };
        assert!(goose.step(16.).contains(&again));
    }

    #[test]
    fn a_task_is_remembered_with_its_answer_its_small_pictures_and_the_names_of_its_files() {
        let mut goose = goose(json!({}));
        goose.play.with(|w| w.tasks.demo = false);
        goose.input(Input::Menu(MenuAct::Ask));
        let pictures = vec![Shot { url: "large".into(), small: "small".into() }];
        goose.input(Input::Panel(PanelAct::Send(Wish {
            text: "What is this?".into(),
            pictures,
            files: vec![parcel("deep.txt")],
            ..Wish::default()
        })));
        assert_eq!(remembered(&goose.step(16.)), None);
        hear(&mut goose, Brain::Done(json!({ "text": "A pond." })));
        let exchange = Exchange {
            at: 1e12,
            talk: Some(1e12),
            prompt: "What is this?".into(),
            pictures: vec!["small".into()],
            files: vec!["deep.txt".into()],
            answer: "A pond.".into(),
            ..Exchange::default()
        };
        assert_eq!(remembered(&goose.step(16.)), Some(&exchange));
    }

    #[test]
    fn a_letter_is_remembered_with_the_note_once_that_arrived() {
        let mut goose = letter_reader();
        letter(&mut goose);
        goose.input(Input::Panel(PanelAct::Read { note: "Good".into() }));
        assert_eq!(remembered(&goose.step(16.)), None);
        goose.input(Input::Replied(1, true));
        let effects = goose.step(16.);
        let Exchange { from, prompt, answer, note, .. } = remembered(&effects).unwrap();
        assert_eq!((from.as_deref(), &prompt[..], &answer[..], &note[..]), (Some("Board"), "An answer", "# Is it done?\n\nYes.", "Good"));
    }

    #[test]
    fn a_reminder_stays_until_it_is_answered() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("remind".into()));
        let first = |goose: &Goose| goose.play.with(|w| w.answers().next());
        assert!(until(&mut goose, |goose, _| first(goose).is_some()));
        let answer = first(&goose).unwrap();
        assert!(goose.reach().iter().any(|r| r.contains(answer.center())));
        click(&mut goose, answer.center());
        assert!(until(&mut goose, |goose, _| first(goose).is_none()));
    }

    /// A goose at the lower right end of a large screen.
    fn far_out(change: Value) -> Goose {
        let mut goose = goose(change);
        goose.input(Input::Resize(Size::new(3840., 2160.)));
        goose.play.with(|w| w.g.at = Point::new(3600., 1950.));
        goose
    }

    const SMALL: Size = Size::new(1280., 720.);

    fn is_on(screen: Size, rect: Rect) -> bool {
        screen.to_rect().intersect(rect) == rect
    }

    #[test]
    fn a_smaller_screen_takes_her_along_with_her_panel_and_her_things() {
        let mut goose = far_out(json!({}));
        let note = goose.play.with(|w| {
            let note = pranks::scraps::note(w).placed(3500., 1900.);
            w.stage.put(note, crate::stage::Depth::Behind, w.now)
        });
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Resize(SMALL));
        goose.step(16.);
        assert!(is_on(SMALL, goose.play.with(|w| w.her_box())));
        assert!(is_on(SMALL, goose.play.node(note, |n| n.bounds()).unwrap()));
        let at = goose.panel().unwrap().at;
        assert!(is_on(SMALL, Rect::from_origin_size(at, (360., 260.))), "{at:?}");
    }

    #[test]
    fn a_question_comes_along_to_a_smaller_screen() {
        for mode in ["normal", "quiet"] {
            let mut goose = far_out(json!({ "mode": mode }));
            goose.input(Input::Poke("remind".into()));
            goose.step(16.);
            goose.input(Input::Resize(SMALL));
            goose.step(16.);
            let answers = |goose: &Goose| goose.play.with(|w| w.answers().collect::<Vec<_>>());
            assert!(answers(&goose).iter().all(|rect| is_on(SMALL, *rect)), "{mode}");
            assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.arrived)));
            assert!(is_on(SMALL, goose.play.with(|w| w.her_box())), "{mode}");
        }
    }

    #[test]
    fn in_the_quiet_corner_she_stays_in_it_when_the_screen_changes() {
        let mut goose = goose(json!({ "mode": "quiet" }));
        goose.play.with(|w| w.g.at = w.home());
        goose.input(Input::Menu(MenuAct::Ask));
        for size in [SMALL, Size::new(3840., 2160.)] {
            goose.input(Input::Resize(size));
            assert_eq!(goose.play.with(|w| w.g.at.distance(w.home())), 0.);
        }
    }

    #[test]
    fn she_comes_back_onto_the_screen_for_the_panel() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("prank:mud".into()));
        assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.g.at.x < -100.)));
        goose.input(Input::Menu(MenuAct::Ask));
        assert!(goose.play.with(|w| w.g.at.x >= 0.));
    }

    #[test]
    fn a_question_stays_whatever_else_there_is_to_say() {
        let asks = |goose: &Goose| goose.play.with(|w| w.answers().next().is_some());
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("remind".into()));
        // Once she was carried away from it, nothing keeps her from her pranks.
        goose.play.drop_everything();
        for _ in 0..12 {
            pranks::start(&goose.play, "dialog");
            let (tap, at) = goose.play.with(|w| {
                let dialog = w.stage.iter().find(|n| n.kind == Kind::Dialog).unwrap();
                (dialog.tap.clone().unwrap(), dialog.buttons[0].center())
            });
            tap(&goose.play, at);
            assert!(until(&mut goose, |goose, _| goose.play.with(|w| w.errand.is_none())));
            assert!(asks(&goose));
        }
    }

    #[test]
    fn she_starts_no_hunt_with_a_question_on_her_lips() {
        let mut goose = goose(json!({}));
        goose.input(Input::Poke("remind".into()));
        goose.input(Input::Settings(Box::new(settings(json!({ "mode": "steroids" })))));
        goose.step(16.);
        assert!(goose.play.with(|w| !w.rampage() && w.answers().next().is_some()));
    }

    #[test]
    fn a_meme_of_the_user_goes_when_its_picture_does() {
        use pranks::scraps::{self, Card};
        let sizes = || vec![Size::new(400., 300.)];
        let with_meme = || {
            let mut goose = goose(json!({}));
            goose.input(Input::Memes(sizes()));
            goose.play.with(|w| {
                w.pile = vec![Card::Own(0)];
                let meme = scraps::meme(w);
                w.stage.put(meme, crate::stage::Depth::Behind, w.now);
                let note = scraps::note(w);
                w.stage.put(note, crate::stage::Depth::Behind, w.now);
            });
            goose
        };
        let papers = |goose: &Goose| goose.play.with(|w| w.stage.count(Kind::Scrap));
        let mut goose = with_meme();
        goose.input(Input::Memes(sizes()));
        assert_eq!(papers(&goose), 2, "nothing changed");
        goose.input(Input::Memes(vec![]));
        assert_eq!(papers(&goose), 1);
        let mut goose = with_meme();
        goose.input(Input::Settings(Box::new(settings(json!({ "helper": "booh" })))));
        goose.input(Input::Memes(sizes()));
        assert_eq!(papers(&goose), 1);
    }

    #[test]
    fn a_film_has_the_screen_to_itself() {
        let mut goose = goose(json!({}));
        goose.input(Input::FullScreen(true));
        assert!(goose.step(16.).contains(&Effect::StepAside(true)));
        assert!(goose.reach().is_empty());
        goose.input(Input::FullScreen(false));
        assert!(goose.step(16.).contains(&Effect::StepAside(false)));
        assert!(!goose.reach().is_empty());
    }

    #[test]
    fn she_only_comes_up_with_something_herself_when_she_may() {
        let busy = |mode, allowed: &[&str]| {
            let all = pranks::of(Helper::Goose).iter().chain(pranks::wild_of(Helper::Goose)).chain(&["chase"]);
            let pranks: HashMap<_, _> = all.map(|id| (*id, allowed.contains(id))).collect();
            let mut goose = goose(json!({ "mode": mode, "pranks": pranks }));
            until(&mut goose, |goose, _| goose.play.with(|w| w.errand.is_some()))
        };
        assert!(busy("normal", &["note"]) && busy("quiet", &["note"]) && busy("steroids", &["chase"]));
        assert!(!busy("normal", &[]) && !busy("quiet", &[]) && !busy("normal", &["chase"]));
    }

    #[test]
    fn the_cursor_shows_what_a_click_would_do() {
        let mut goose = goose(json!({}));
        let at = middle(&goose);
        goose.input(Input::Pointer(at, Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Grab);
        goose.input(Input::Press(at));
        assert_eq!(goose.cursor(), Cursor::Grabbing);
        goose.input(Input::Release(at));
        goose.input(Input::Pointer(Point::new(5., 5.), Look::Arrow));
        assert_eq!(goose.cursor(), Cursor::Arrow);
    }

    #[test]
    fn she_does_not_jump_when_the_system_asks_for_less_motion() {
        let mut goose = goose(json!({}));
        goose.input(Input::Calm(true));
        goose.play.with(|w| w.startle());
        assert!(goose.play.with(|w| w.g.startled < 0.));
        goose.input(Input::Calm(false));
        goose.play.with(|w| w.startle());
        assert!(goose.play.with(|w| w.g.startled >= 0.));
    }

    #[test]
    fn whatever_she_does_can_be_drawn() {
        for helper in ["goose", "booh"] {
            let mut goose = goose(json!({ "helper": helper, "mode": "steroids" }));
            until(&mut goose, |goose, _| {
                let mut paper = Paper::default();
                goose.draw(&mut paper);
                assert_eq!(paper.open, 0);
                assert!(paper.strokes > 0 || goose.play.with(|w| w.g.hidden));
                false
            });
        }
    }

    #[test]
    fn a_page_cannot_be_quit() {
        let goose = goose(json!({}));
        goose.play.with(|w| w.can_quit = false);
        assert!(!goose.acts().contains(&MenuAct::Quit));
        goose.play.with(|w| (w.can_quit, w.real_pointer) = (true, false));
        assert!(goose.acts().contains(&MenuAct::Quit));
    }

    #[test]
    fn what_is_picked_from_the_menu_takes_the_place_of_what_she_is_up_to() {
        for act in [MenuAct::Meme, MenuAct::Note, MenuAct::Stick] {
            let mut goose = goose(json!({}));
            goose.input(Input::Poke("prank:mud".into()));
            goose.step(16.);
            goose.input(Input::Menu(act));
            let held = |goose: &Goose| goose.play.with(|w| w.errand.as_ref().is_some_and(|e| e.held.is_some()));
            assert!(until(&mut goose, |goose, _| held(goose)), "{act:?}");
        }
    }

    #[test]
    fn a_task_that_runs_leaves_no_time_for_paper() {
        let mut goose = goose(json!({}));
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(send("Write a shopping list")));
        for act in [MenuAct::Meme, MenuAct::Note, MenuAct::Stick] {
            assert!(!goose.acts().contains(&act), "{act:?}");
        }
    }

    #[test]
    fn the_settings_can_try_something_while_her_panel_is_open() {
        let mut goose = goose(json!({}));
        goose.input(Input::Menu(MenuAct::Ask));
        goose.step(16.);
        goose.input(Input::Poke("honk".into()));
        assert!(goose.panel().is_none());
        assert!(goose.step(16.).iter().any(|e| matches!(e, Effect::Sound(Cue::Honk { .. }))));
        goose.input(Input::Menu(MenuAct::Ask));
        goose.input(Input::Panel(send("Write a shopping list")));
        goose.input(Input::Poke("honk".into()));
        assert!(goose.panel().is_some());
    }

    #[test]
    fn a_sound_somebody_asks_for_is_heard_at_night_as_well() {
        let mut goose = goose(json!({ "night": true, "nightHours": ["11:00", "13:00"], "doneSound": "wood" }));
        goose.play.with(World::chime);
        assert!(clips(&goose.step(16.)).is_empty());
        goose.input(Input::Poke("done".into()));
        assert_eq!(clips(&goose.step(16.)), ["done-wood"]);
        goose.input(Input::Poke("prank:egg".into()));
        let mut heard = false;
        until(&mut goose, |goose, effects| {
            heard |= clips(effects).contains(&"egg");
            goose.play.now() > 5000.
        });
        assert!(heard);
        until(&mut goose, |_, _| false);
        goose.play.with(World::chime);
        assert!(clips(&goose.step(16.)).is_empty());
    }
}
