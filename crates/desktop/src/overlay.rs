use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use goose_brain::Verdict;
use goose_core::kurbo::{Point, Size, Vec2};
use goose_core::{Effect, Goose, Helper, Input, Look, MenuAct, PanelAct, Start, WindowInFront};
use interprocess::local_socket::Listener;
use semver::Version;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::WindowId;

use crate::brain::{self, Brain};
use crate::clock::moment;
use crate::desk::front::{self, Cinema};
use crate::desk::tray::Tray;
use crate::desk::update::{Stand, Updates};
use crate::desk::{autostart, calm, dark, links, screen, single};
use crate::files::Files;
use crate::paint::{Letters, Pixels};
use crate::sound::Speaker;
use crate::stage::Stage;
use crate::store::{self, Store};
use crate::web::{Ask, Heard, Kind, Order, Pane, Program, let_go};
use crate::words::Words;

/// The desktop needs a frame to take the goose out of its picture.
const FRAME: Duration = Duration::from_millis(60);
/// A web view takes half a minute to open on a busy computer, but not longer than this.
const PATIENCE: Duration = Duration::from_secs(90);

/// What the other threads have to say.
enum News {
    Ask(Kind, Ask),
    Gone(Kind, u32),
    Answer(Kind, u64, Result<Value, String>),
    /// What the brain says of the task with this number.
    Brain(u32, goose_core::Brain),
    /// What was asked for comes along with the answer.
    Agenda(Value, Value),
    Feeds(Value, Value),
    Replied(u32, Value),
    Ideas(Value),
    Update(Stand),
    Screenshot(Option<Pixels>),
    /// Somebody picked something beside the clock.
    Menu(MenuAct),
    Again,
    #[cfg(windows)]
    Quit,
}

type Tell = Arc<dyn Fn(News) + Send + Sync>;

#[derive(Clone, Copy, PartialEq)]
enum End {
    Quit,
    Restart,
}

/// Lets her loose until somebody quits. Returns whether the program shall start once more.
pub fn run(store: Store, files: Files, version: Version, config: &Path, place: Listener) -> Result<bool, Box<dyn std::error::Error>> {
    let mut events = EventLoop::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        events.with_activation_policy(ActivationPolicy::Accessory);
    }
    let events = events.build()?;
    let (proxy, again) = (events.create_proxy(), events.create_proxy());
    // Once the loop is over nobody is interested any more.
    let tell: Tell = Arc::new(move |news| drop(proxy.send_event(news)));

    single::listen(place, move || again.send_event(News::Again).is_ok());
    #[cfg(windows)]
    {
        let quit = tell.clone();
        crate::desk::installer::listen(move || quit(News::Quit));
    }
    let (hear, stand) = (tell.clone(), tell.clone());
    let updates = Updates::new(version, config, Box::new(move |new| stand(News::Update(new.clone()))));
    let words = Words::of(&store.saved());
    let mut overlay = Overlay {
        letters: Letters::new(&files),
        speaker: Speaker::new(files.clone()),
        brain: Brain::new(Arc::new(move |task, news| hear(News::Brain(task, news))))?,
        tell,
        files,
        store,
        words,
        updates,
        program: Program::at(std::env::current_exe()?)?,
        panes: HashMap::new(),
        stage: None,
        tray: None,
        goose: None,
        cinema: Cinema::default(),
        film: false,
        autostart: false,
        view: None,
        outline: String::new(),
        grip: Vec2::new(1., 1.),
        menu: Point::ZERO,
        pointer: Point::ZERO,
        pressed: false,
        playing: false,
        unread: Unread::default(),
        last: Instant::now(),
        next: Instant::now(),
        second: Instant::now(),
        patience: Instant::now() + PATIENCE,
        end: None,
        failure: None,
    };
    events.run_app(&mut overlay)?;
    match overlay.failure {
        Some(failure) => Err(failure),
        None => Ok(overlay.end == Some(End::Restart)),
    }
}

struct Overlay {
    tell: Tell,
    files: Files,
    letters: Letters,
    speaker: Speaker,
    store: Store,
    words: Words,
    brain: Brain,
    updates: Arc<Updates>,
    program: Program,
    panes: HashMap<Kind, Pane>,
    stage: Option<Stage>,
    /// Not every desktop has room for one.
    tray: Option<Tray>,
    /// Not there before the settings are.
    goose: Option<Goose>,
    cinema: Cinema,
    film: bool,
    /// Whether the system starts her with the computer.
    autostart: bool,
    /// What the panel shows, while it is open.
    view: Option<Value>,
    outline: String,
    grip: Vec2,
    menu: Point,
    pointer: Point,
    /// A button went down on her and is not up yet.
    pressed: bool,
    playing: bool,
    unread: Unread,
    last: Instant,
    next: Instant,
    second: Instant,
    /// How long she waits for what version 1.0 left.
    patience: Instant,
    end: Option<End>,
    failure: Option<Box<dyn std::error::Error>>,
}

/// Which calendars and feeds could not be read the last time, and why.
#[derive(Default)]
struct Unread(Vec<Value>);

impl Unread {
    /// Not every feed is asked each time, and the others keep what they had.
    fn note(&mut self, asked: &Value, troubles: &Value) {
        let was_asked = |id: &Value| asked.as_array().is_some_and(|all| all.iter().any(|one| one["id"] == *id));
        self.0.retain(|old| !was_asked(&old["id"]));
        self.0.extend(troubles.as_array().into_iter().flatten().cloned());
    }
}

impl ApplicationHandler<News> for Overlay {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.stage.is_some() {
            return;
        }
        match Stage::open(events, self.letters.clone(), self.files.clone()) {
            Ok(stage) => self.stage = Some(stage),
            Err(e) => {
                self.failure = Some(e);
                return events.exit();
            }
        }
        #[cfg(target_os = "macos")]
        {
            let tell = self.tell.clone();
            crate::desk::reopen::listen(move || tell(News::Again));
        }
        if !self.store.is_new() || !store::has_past() || self.pane(Kind::Handover).is_none() {
            self.begin();
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, news: News) {
        match news {
            News::Ask(kind, ask) => self.asked(kind, ask),
            News::Gone(kind, pid) => match (kind, let_go(&mut self.panes, kind, pid)) {
                (Kind::Handover, _) => self.begin(),
                // The system closed it, so the page never said so.
                (Kind::Panel, Some(_)) if self.view.is_some() => self.input(Input::Panel(PanelAct::Close)),
                (Kind::Settings, Some(pane)) if pane.called => self.open_settings(),
                _ => {}
            },
            News::Answer(kind, id, answer) => self.order(kind, &Order::Reply { id, answer }),
            News::Brain(task, news) => self.input(Input::Brain(task, news)),
            // One about other calendars than there are by now comes too late.
            News::Agenda(asked, answer) if asked == self.store.saved()["calendars"] => {
                self.input(agenda(&asked, &answer));
                self.note_troubles(&asked, &answer);
            }
            News::Agenda(..) => {}
            News::Feeds(asked, answer) if are_among(&asked, &self.store.saved()["feeds"]) => {
                self.input(feeds(&answer));
                self.note_troubles(&asked, &answer);
            }
            News::Feeds(..) => {}
            News::Replied(id, answer) => self.input(Input::Replied(id, answer.get("result").is_some())),
            News::Ideas(answer) => {
                if let Ok(ideas) = read(answer["result"].clone()) {
                    self.input(Input::Ideas(ideas));
                }
            }
            News::Update(stand) => {
                let payload = json!(stand);
                self.order(Kind::Settings, &Order::Event { name: "update".into(), payload });
                match stand {
                    Stand::Ready { .. } => self.input(Input::Molted),
                    Stand::Available { version } if !self.updates.is_automatic() => self.point_to(version),
                    _ => {}
                }
            }
            News::Screenshot(pixels) => {
                let Some(stage) = &mut self.stage else { return };
                stage.window().set_content_protected(false);
                let studio = pixels.zip(stage.studio());
                let worked = studio.map(|(pixels, studio)| studio.screen(pixels)).is_some();
                self.input(Input::Screenshot(worked));
            }
            News::Menu(act) => {
                self.input(Input::Menu(act));
                if let Some(tray) = &mut self.tray {
                    tray.picked();
                }
            }
            News::Again => self.open_settings(),
            #[cfg(windows)]
            News::Quit => self.end = Some(End::Quit),
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.end = Some(End::Quit),
            WindowEvent::RedrawRequested => {
                if let Some(stage) = &mut self.stage {
                    stage.stain();
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.follow_pointer();
                let robbed = self.goose.as_ref().is_some_and(Goose::robbed);
                match (button, state) {
                    // Any button gives the pointer back.
                    (_, ElementState::Pressed) if robbed || button == MouseButton::Left => self.press(self.pointer),
                    (_, ElementState::Released) if self.pressed => self.release(self.pointer),
                    (MouseButton::Right, ElementState::Released) => self.input(Input::RightClick(self.pointer)),
                    _ => {}
                }
            }
            WindowEvent::Touch(touch) => {
                let Some(stage) = &self.stage else { return };
                let at = touch.location.to_logical(stage.scale());
                let at = Point::new(at.x, at.y);
                match touch.phase {
                    TouchPhase::Started => self.press(at),
                    TouchPhase::Moved => self.input(Input::Pointer(at, Look::Arrow)),
                    TouchPhase::Ended | TouchPhase::Cancelled => self.release(at),
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if Instant::now() >= self.next {
            self.frame(events);
            let pause = self.stage.as_ref().map_or(FRAME, Stage::pause);
            self.next = (self.next + pause).max(Instant::now());
        }
        if self.end.is_some() {
            // The windows close when they lose their goose.
            self.panes.clear();
            return events.exit();
        }
        events.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}

impl Overlay {
    fn begin(&mut self) {
        let Some(stage) = &self.stage else { return };
        let can = crate::desk::can();
        self.words = Words::of(&self.store.saved());
        self.letters.speak(self.words.language);
        self.goose = Some(Goose::new(Start {
            size: stage.size(),
            settings: self.store.settings(),
            words: self.words.texts.into(),
            moment: moment(),
            memory: self.store.memory().clone(),
            letters: Box::new(self.letters.clone()),
            real_pointer: can.real_pointer,
            moves_windows: can.moves_windows,
            copies_screen: can.copies_screen,
            can_quit: true,
            demo: false,
            seed: fastrand::u64(..),
        }));
        self.last = Instant::now();
        self.heed_system();
        self.speaker.honks(self.store.honks());
        self.lay_out_memes();
        // The system has the last word, because somebody may have thrown her out of its own list.
        if let Ok(on) = autostart::is_on() {
            self.autostart = on;
            // The program may have moved since the entry was written.
            if on && let Err(e) = autostart::set(true) {
                eprintln!("the start with the computer could not be renewed: {e}");
            }
            if on != (self.store.saved()["autostart"] == true) {
                complain(self.change(object(json!({ "autostart": on })), None));
            }
        }
        let tell = self.tell.clone();
        self.tray = Tray::open(move |act| tell(News::Menu(act))).inspect_err(|e| eprintln!("no icon beside the clock: {e}")).ok();
        self.pick();
        self.updates.clone().watch();
    }

    /// Says once that there is a version nobody but the user can install.
    fn point_to(&mut self, version: String) {
        const TOLD: &str = "goose-newer";
        if self.store.memory().get(TOLD) == Some(&version) {
            return;
        }
        let page = format!("https://github.com/junkerderprovinz/desktop-goose-unleashed/releases/tag/v{version}");
        self.input(Input::Newer { version, page });
    }

    fn note_troubles(&mut self, asked: &Value, answer: &Value) {
        self.unread.note(asked, &answer["result"]["troubles"]);
        let payload = json!(self.unread.0);
        self.order(Kind::Settings, &Order::Event { name: "troubles".into(), payload });
    }

    fn input(&mut self, input: Input) {
        if let Some(goose) = &mut self.goose {
            goose.input(input);
        }
    }

    fn frame(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        if self.goose.is_none() {
            if now > self.patience {
                self.panes.remove(&Kind::Handover);
            }
            return;
        }
        let ms = (now - self.last).as_secs_f64() * 1000.;
        self.last = now;
        if now >= self.second {
            self.second = now + Duration::from_secs(1);
            self.look_around(events);
        }
        self.follow_pointer();
        let beat = self.speaker.band();
        if beat.is_some() || self.playing {
            self.playing = beat.is_some();
            self.input(Input::Band(beat));
        }
        let effects = self.goose.as_mut().map(|goose| goose.step(ms)).unwrap_or_default();
        for effect in effects {
            self.carry_out(effect);
        }
        self.arrange();
        if let (Some(stage), Some(goose)) = (&mut self.stage, &self.goose) {
            stage.draw(goose);
        }
    }

    fn look_around(&mut self, events: &ActiveEventLoop) {
        self.input(Input::Clock(moment()));
        self.panes.retain(|kind, pane| *kind == Kind::Settings || !pane.is_forgotten());
        let ours = self.ours();
        let Some(stage) = &mut self.stage else { return };
        let (moved, mended) = (stage.fit(events), stage.mend(events));
        let (size, film) = (stage.size(), self.cinema.is_open(stage.screen(), &ours));
        if moved {
            self.input(Input::Resize(size));
        }
        if mended {
            self.lay_out_memes();
        }
        if film != self.film {
            self.film = film;
            self.input(Input::FullScreen(film));
        }
        self.heed_system();
        if let (Some(tray), Some(goose)) = (&mut self.tray, &self.goose) {
            let settings = self.store.settings();
            tray.offer(goose.acts(), settings.sound, settings.mode, &self.words);
        }
    }

    fn heed_system(&mut self) {
        let Some(stage) = &self.stage else { return };
        let dark = dark::is_wanted(stage.window());
        self.input(Input::Dark(dark));
        self.input(Input::Calm(calm::is_wanted()));
    }

    fn follow_pointer(&mut self) {
        let (Some(stage), Some(goose)) = (&mut self.stage, &mut self.goose) else { return };
        if let Some(at) = stage.pointer().filter(|at| *at != self.pointer) {
            self.pointer = at;
            goose.input(Input::Pointer(at, Look::Arrow));
        }
        let robbed = goose.robbed();
        stage.take(if self.pressed || robbed { vec![stage.size().to_rect()] } else { goose.reach() });
        stage.show_cursor((!robbed).then(|| goose.cursor()));
    }

    fn press(&mut self, at: Point) {
        self.pressed = true;
        self.input(Input::Press(at));
    }

    fn release(&mut self, at: Point) {
        self.pressed = false;
        self.input(Input::Release(at));
    }

    /// The processes whose windows she takes no notice of. The settings are a window like any other to her.
    fn ours(&self) -> Vec<u32> {
        let panes = self.panes.iter().filter(|(kind, _)| **kind != Kind::Settings);
        panes.map(|(_, pane)| pane.pid).chain([std::process::id()]).collect()
    }

    fn carry_out(&mut self, effect: Effect) {
        let Some(stage) = &mut self.stage else { return };
        match effect {
            Effect::Sound(cue) => self.speaker.play(cue),
            Effect::Change(patch) => complain(self.change(object(patch), None)),
            Effect::Menu { at, name, acts } => {
                self.menu = at;
                let settings = self.store.settings();
                let view = json!({ "name": name, "acts": acts, "sound": settings.sound, "mode": settings.mode });
                if let Some(pane) = self.pane(Kind::Menu) {
                    pane.show(json!({ "view": view }), false);
                }
            }
            Effect::NoMenu => self.hide(Kind::Menu),
            Effect::Panel(Some(view)) => {
                let unasked = view.phase == "letter";
                self.view = Some(json!(view));
                self.show_panel(unasked);
            }
            Effect::Panel(None) => {
                self.view = None;
                self.hide(Kind::Panel);
            }
            Effect::OpenSettings => self.open_settings(),
            Effect::Quit => self.end = Some(End::Quit),
            Effect::Restart => self.end = Some(End::Restart),
            Effect::SetPointer(at) => stage.set_pointer(at),
            Effect::AskFront => {
                let (corner, scale) = (stage.screen().origin().to_vec2(), stage.scale());
                let found = front::find(&self.ours());
                let front = found.map(|(id, rect)| WindowInFront { id, place: (rect - corner).scale_from_origin(1. / scale) });
                self.input(Input::Front(front));
            }
            Effect::MoveWindow { id, x } => front::shift(id, (x * stage.scale() + stage.screen().x0).round() as i32),
            Effect::AskScreenshot => {
                // Kept out of the picture, or the goose would be in it a second time.
                stage.window().set_content_protected(true);
                let (place, tell) = (stage.screen(), self.tell.clone());
                thread::spawn(move || {
                    thread::sleep(FRAME);
                    tell(News::Screenshot(screen::copy(place)));
                });
            }
            Effect::StepAside(aside) => {
                stage.step_aside(aside);
                if aside {
                    if let Some(pane) = self.panes.get_mut(&Kind::Panel) {
                        pane.step_aside();
                    }
                    self.hide(Kind::Menu);
                } else {
                    self.show_panel(true);
                }
            }
            Effect::Agenda { from, to } => {
                let calendars = self.store.saved()["calendars"].take();
                let wish = json!({ "wish": "agenda", "calendars": calendars, "from": from as i64, "to": to as i64 });
                let tell = self.tell.clone();
                self.brain.wish(wish, move |answer| tell(News::Agenda(calendars, answer)));
            }
            Effect::Feeds(feeds) => {
                let wish = json!({ "wish": "news", "feeds": feeds });
                let tell = self.tell.clone();
                self.brain.wish(wish, move |answer| tell(News::Feeds(json!(feeds), answer)));
            }
            Effect::Reply { id, feed, to, note } => {
                let wish = json!({ "wish": "reply", "feed": feed, "to": to, "note": note });
                let tell = self.tell.clone();
                self.brain.wish(wish, move |answer| tell(News::Replied(id, answer)));
            }
            Effect::Ideas(like) => {
                let tell = self.tell.clone();
                self.brain.wish(brain::ideas(&like, &self.store.settings()), move |answer| tell(News::Ideas(answer)));
            }
            Effect::OpenLink(url) => {
                if let Err(e) = links::open(&url) {
                    eprintln!("could not be opened: {e}");
                }
            }
            Effect::Keep { key, value } => complain(self.store.keep(key, value)),
            // Only a server has a password, and only a web page has things lying around.
            Effect::Password(_) | Effect::Haunt => {}
            Effect::Task { id, prompt, pictures, before, files } => {
                self.brain.work(id, brain::task(&prompt, &pictures, &before, &files, &self.store.settings()));
            }
            Effect::Remember(exchange) => complain(self.store.remember(json!(exchange))),
            Effect::Answer { id, ok, instead } => self.brain.answer(id, Verdict::of(ok, instead)),
            Effect::StopTask => self.brain.stop(),
        }
    }

    /// Saves a change of the settings and lets everybody know except the window it came from.
    fn change(&mut self, patch: Map<String, Value>, from: Option<Kind>) -> std::io::Result<()> {
        let before = self.store.saved();
        let done = self.store.change(patch);
        let now = self.store.saved();
        if now == before {
            return done;
        }
        // On Windows the pages share their storage and have told each other, and an echo would overwrite what came since.
        if !cfg!(windows) || from.is_none() {
            for (_, pane) in self.panes.iter_mut().filter(|(kind, _)| Some(**kind) != from) {
                pane.tell(&Order::Event { name: "settings".into(), payload: now.clone() });
            }
        }
        let words = Words::of(&now);
        if words != self.words {
            self.words = words;
            self.letters.speak(words.language);
            self.input(Input::Words(words.texts.into()));
            self.order(Kind::Settings, &Order::Title(words.text("settings")));
        }
        if now["theme"] != before["theme"] {
            self.order(Kind::Settings, &Order::Theme(now["theme"].clone()));
        }
        self.input(Input::Settings(Box::new(self.store.settings())));
        if now["helper"] != before["helper"] {
            self.lay_out_memes();
            self.pick();
        }
        if let Some(on) = now["autostart"].as_bool().filter(|on| *on != self.autostart) {
            self.autostart = on;
            if autostart::set(on).is_err() {
                self.autostart = !on;
                return self.change(object(json!({ "autostart": !on })), None);
            }
        }
        done
    }

    /// Shows the pictures of the helper to the painter and tells her how large they are.
    fn lay_out_memes(&mut self) {
        let memes = self.store.settings().helper.map(|helper| self.store.memes(helper)).unwrap_or_default();
        let (sizes, files) = memes.into_iter().filter_map(|file| Some((Pixels::size(&file)?, file))).unzip();
        if let Some(studio) = self.stage.as_mut().and_then(Stage::studio) {
            studio.own(files);
        }
        self.input(Input::Memes(sizes));
    }

    /// The window of this kind, which opens when there is none.
    fn pane(&mut self, kind: Kind) -> Option<&mut Pane> {
        if !self.panes.contains_key(&kind) {
            let title = if kind == Kind::Settings { self.words.text("settings") } else { "Desktop Goose Unleashed".into() };
            let tell = self.tell.clone();
            let ear = move |heard| match heard {
                Heard::Ask(ask) => tell(News::Ask(kind, ask)),
                Heard::Gone(pid) => tell(News::Gone(kind, pid)),
            };
            match Pane::open(&self.program, kind, title, self.store.saved(), ear) {
                Ok(pane) => drop(self.panes.insert(kind, pane)),
                Err(e) => eprintln!("the {} did not open: {e}", kind.name()),
            }
        }
        self.panes.get_mut(&kind)
    }

    fn order(&mut self, kind: Kind, order: &Order) {
        if let Some(pane) = self.panes.get_mut(&kind) {
            pane.tell(order);
        }
    }

    fn hide(&mut self, kind: Kind) {
        if let Some(pane) = self.panes.get_mut(&kind) {
            pane.hide();
        }
    }

    fn open_settings(&mut self) {
        // Before that the pages would find nothing in place of what version 1.0 left.
        if self.goose.is_none() {
            return;
        }
        // Whoever closed the question for a helper gets it once more.
        if self.store.is_new() && !self.panes.contains_key(&Kind::Picker) {
            return self.pick();
        }
        let is_open = self.panes.contains_key(&Kind::Settings);
        if let Some(pane) = self.pane(Kind::Settings).filter(|_| is_open) {
            pane.front();
        }
    }

    fn show_panel(&mut self, unasked: bool) {
        let Some(view) = self.view.as_ref().filter(|_| !self.stage.as_ref().is_some_and(Stage::is_aside)) else { return };
        let props = json!({ "view": view, "outline": self.outline, "grip": [self.grip.x, self.grip.y] });
        if let Some(pane) = self.pane(Kind::Panel) {
            pane.show(props, unasked);
        }
    }

    /// Asks for a helper as long as there is none.
    fn pick(&mut self) {
        let settings = self.store.settings();
        if settings.helper.is_some() {
            return self.hide(Kind::Picker);
        }
        let names: HashMap<_, _> = Helper::ALL.iter().map(|helper| (helper.id(), settings.name(*helper))).collect();
        let view = json!({ "names": names });
        if let Some(pane) = self.pane(Kind::Picker) {
            pane.show(json!({ "view": view }), false);
        }
    }

    fn arrange(&mut self) {
        let seat = self.goose.as_ref().and_then(Goose::panel);
        if let Some(seat) = &seat
            && (seat.outline != self.outline || seat.grip != self.grip)
        {
            self.outline.clone_from(&seat.outline);
            self.grip = seat.grip;
            self.show_panel(true);
        }
        let Some(stage) = &self.stage else { return };
        let (corner, scale, room) = (stage.screen().origin(), stage.scale(), stage.size());
        for (kind, pane) in &mut self.panes {
            let Some(size) = pane.size else { continue };
            let at = match kind {
                Kind::Panel => seat.as_ref().filter(|_| !stage.is_aside()).map(|seat| seat.at),
                Kind::Menu => Some(beside(self.menu, size, room)),
                Kind::Picker => Some(((room - size).to_vec2() / 2.).to_point()),
                Kind::Settings | Kind::Handover => None,
            };
            if let Some(at) = at {
                pane.put(at, corner, scale);
                // On Linux the window sees to its margin itself.
                if !cfg!(target_os = "linux") {
                    pane.follow(self.pointer);
                }
            }
        }
    }

    fn asked(&mut self, kind: Kind, Ask { id, name, args }: Ask) {
        let answer = match name.as_str() {
            "ready" => {
                if let Some(pane) = self.panes.get_mut(&kind) {
                    pane.ready();
                }
                Ok(Value::Null)
            }
            "size" => read(args).map(|Room { width, height }| self.measured(kind, Size::new(width, height))),
            "hold" => {
                if let Some(pane) = self.panes.get_mut(&kind) {
                    pane.held = args["on"] == true;
                }
                Ok(Value::Null)
            }
            "came" => {
                if let Some(pane) = self.panes.get_mut(&kind) {
                    pane.called = false;
                }
                Ok(Value::Null)
            }
            "act" => self.act(kind, args),
            "escape" => {
                // The one for the menu is not meant for the panel behind it.
                if kind != Kind::Menu {
                    self.input(Input::Escape);
                }
                self.left(kind);
                Ok(Value::Null)
            }
            "left" => {
                self.left(kind);
                Ok(Value::Null)
            }
            "changed" => self.change(object(args["settings"].clone()), Some(kind)).map(|()| Value::Null).map_err(|e| e.to_string()),
            "poke" => {
                self.speaker.test();
                self.input(Input::Poke(args["what"].as_str().unwrap_or_default().into()));
                Ok(Value::Null)
            }
            "honks" => read(args).map(|Honks { files }| self.keep_honks(&files)),
            "memes" => read(args).map(|memes| self.keep_memes(&memes)),
            "handover" => read(args).map(|past| self.take_over(past)),
            "open_url" => links::open(args["url"].as_str().unwrap_or_default()).map(|()| Value::Null),
            "history" => Ok(json!(self.store.history())),
            "forget" => self.store.forget().map(|()| Value::Null).map_err(|e| e.to_string()),
            "troubles" => Ok(json!(self.unread.0)),
            "update_stand" => Ok(json!(self.updates.about())),
            "update_auto" => self.updates.set_auto(args["on"] == true).map(|()| Value::Null),
            "update_restart" => {
                self.end = Some(End::Restart);
                Ok(Value::Null)
            }
            "update_check" => return self.later(kind, id, |updates| updates.check()),
            "update_install" => return self.later(kind, id, |updates| updates.install()),
            "wish" => {
                let tell = self.tell.clone();
                return self.brain.wish(args, move |answer| tell(News::Answer(kind, id, Ok(answer))));
            }
            _ => Err(format!("nobody knows {name}")),
        };
        self.order(kind, &Order::Reply { id, answer });
    }

    fn later(&self, kind: Kind, id: u64, work: impl FnOnce(&Updates) + Send + 'static) {
        let (updates, tell) = (self.updates.clone(), self.tell.clone());
        thread::spawn(move || {
            work(&updates);
            tell(News::Answer(kind, id, Ok(Value::Null)));
        });
    }

    fn measured(&mut self, kind: Kind, size: Size) -> Value {
        if let Some(pane) = self.panes.get_mut(&kind) {
            pane.size = Some(size);
        }
        if kind == Kind::Panel {
            self.input(Input::PanelSize(size));
        }
        Value::Null
    }

    fn act(&mut self, kind: Kind, args: Value) -> Result<Value, String> {
        match kind {
            Kind::Panel => {
                let act = read(args)?;
                self.input(Input::Panel(act));
            }
            Kind::Menu => {
                let act: MenuAct = read(args["act"].clone())?;
                self.hide(kind);
                self.input(Input::Menu(act));
            }
            Kind::Picker => {
                let helper: Helper = read(args["helper"].clone())?;
                complain(self.change(object(json!({ "helper": helper })), None));
                self.input(Input::Poke("honk".into()));
            }
            Kind::Settings | Kind::Handover => {}
        }
        Ok(Value::Null)
    }

    /// Somebody turned away from the window.
    fn left(&mut self, kind: Kind) {
        if kind == Kind::Menu {
            self.hide(kind);
        }
    }

    fn keep_honks(&mut self, files: &[String]) -> Value {
        let files = unpack(files);
        complain(self.store.set_honks(&files));
        json!(self.speaker.honks(files))
    }

    fn keep_memes(&mut self, memes: &Memes) -> Value {
        for (helper, files) in memes {
            complain(self.store.set_memes(*helper, &unpack(files)));
        }
        self.lay_out_memes();
        Value::Null
    }

    /// Moves in with everything version 1.0 kept in the web view.
    fn take_over(&mut self, past: Past) -> Value {
        for (key, value) in past.memory {
            complain(self.store.keep(&key, value));
        }
        complain(self.store.set_honks(&unpack(&past.honks)));
        self.keep_memes(&past.memes);
        // Last, because with the settings the move counts as done.
        complain(self.store.change(past.settings));
        // The window has nothing left to do, and its end lets the goose begin.
        self.panes.remove(&Kind::Handover);
        Value::Null
    }
}

#[derive(Deserialize)]
struct Room {
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct Honks {
    files: Vec<String>,
}

type Memes = HashMap<Helper, Vec<String>>;

#[derive(Deserialize)]
struct Past {
    settings: Map<String, Value>,
    memory: HashMap<String, String>,
    honks: Vec<String>,
    memes: Memes,
}

fn read<T: serde::de::DeserializeOwned>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| e.to_string())
}

fn object(value: Value) -> Map<String, Value> {
    if let Value::Object(object) = value { object } else { Map::new() }
}

fn unpack(files: &[String]) -> Vec<Vec<u8>> {
    files.iter().filter_map(|file| BASE64_STANDARD.decode(file).ok()).collect()
}

fn complain(done: std::io::Result<()>) {
    if let Err(e) = done {
        eprintln!("could not be saved: {e}");
    }
}

/// The answer of the calendars. Without one none of those asked could be read.
fn agenda(asked: &Value, answer: &Value) -> Input {
    let found = &answer["result"];
    let unread = found["troubles"].as_array().or(asked.as_array()).into_iter().flatten().map(|one| one["id"].clone()).collect();
    Input::Agenda { events: read(found["events"].clone()).unwrap_or_default(), unread }
}

/// What is in the feeds that could be read.
fn feeds(answer: &Value) -> Input {
    Input::Feeds(read(answer["result"]["feeds"].clone()).unwrap_or_default())
}

/// Whether nobody has taken away or changed one of these feeds since they were asked.
fn are_among(asked: &Value, feeds: &Value) -> bool {
    let feeds = feeds.as_array().map(Vec::as_slice).unwrap_or_default();
    asked.as_array().is_some_and(|asked| asked.iter().all(|feed| feeds.contains(feed)))
}

/// Where a box opened at a point fits onto the screen.
fn beside(at: Point, size: Size, room: Size) -> Point {
    let fit = |at: f64, size: f64, room: f64| at.min(room - size - 4.).max(4.);
    Point::new(fit(at.x, size.width, room.width), fit(at.y, size.height, room.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trouble_stays_until_its_connection_is_read_again() {
        let trouble = |id| json!({ "id": id, "problem": "badLogin", "params": {} });
        let (pond, farm, post) = (json!({ "id": 1 }), json!({ "id": 2 }), json!({ "id": 3 }));
        let mut unread = Unread::default();
        unread.note(&json!([pond]), &json!([trouble(1)]));
        unread.note(&json!([farm, post]), &json!([trouble(2), trouble(3)]));
        unread.note(&json!([farm]), &json!([]));
        assert_eq!(unread.0, [trouble(1), trouble(3)]);
    }

    #[test]
    fn the_menu_stays_on_the_screen() {
        let (size, room) = (Size::new(200., 240.), Size::new(1920., 1080.));
        assert_eq!(beside(Point::new(300., 300.), size, room), Point::new(300., 300.));
        assert_eq!(beside(Point::new(1900., 1070.), size, room), Point::new(1716., 836.));
        assert_eq!(beside(Point::new(-5., 0.), size, room), Point::new(4., 4.));
    }

    #[test]
    fn the_calendars_without_an_answer_come_along_with_the_events() {
        let event = json!({ "calendar": 1, "id": "1", "title": "Dentist", "start": 1000, "end": 2000, "allDay": false });
        let read = |answer| {
            let Input::Agenda { events, unread } = agenda(&json!([{ "id": 1 }, { "id": 2 }]), &answer) else { unreachable!() };
            (events.iter().map(|e| (e.calendar.clone(), e.title.clone())).collect::<Vec<_>>(), unread)
        };
        let dentist = vec![(json!(1), "Dentist".to_string())];
        assert_eq!(read(json!({ "result": { "events": [event], "troubles": [] } })), (dentist.clone(), vec![]));
        assert_eq!(read(json!({ "result": { "events": [event], "troubles": [{ "id": 2 }] } })), (dentist, vec![json!(2)]));
        assert_eq!(read(json!({ "problem": "noServer" })), (vec![], vec![json!(1), json!(2)]));
    }

    #[test]
    fn a_feed_arrives_with_its_notices() {
        let notice = json!({ "id": "a", "title": "Bread", "link": null });
        let answer = json!({ "result": { "feeds": [{ "id": 4, "source": "Pond", "notices": [notice] }], "troubles": [] } });
        assert!(matches!(feeds(&answer), Input::Feeds(found) if found[0].id == 4 && found[0].notices[0].title == "Bread"));
        assert!(matches!(feeds(&json!({ "problem": "noServer" })), Input::Feeds(found) if found.is_empty()));
    }

    #[test]
    fn a_feed_with_another_address_waits_for_an_answer_of_its_own() {
        let feed = |url| json!({ "id": 1, "url": url });
        let other = json!({ "id": 2, "url": "https://pond.example" });
        assert!(are_among(&json!([feed("https://a.example")]), &json!([other, feed("https://a.example")])));
        assert!(!are_among(&json!([other, feed("https://a.example")]), &json!([other, feed("https://b.example")])));
        assert!(!are_among(&json!([other]), &Value::Null));
    }
}
