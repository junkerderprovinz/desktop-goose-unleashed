//! The windows with web pages. Each is a process of its own, because a web view and the goose both want the main thread.

pub mod page;
mod wire;

use std::collections::HashMap;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use goose_core::kurbo::{Point, Rect, Size};
use serde_json::Value;

use crate::desk::update;
pub use wire::{Ask, Kind, Order, Place};

/// A window put away comes back faster than a new one, but it costs memory until then.
const KEPT: Duration = Duration::from_secs(120);
/// How long a window that comes by itself lets clicks through when it comes up right under the pointer.
const SURPRISE: Duration = Duration::from_secs(2);
/// Room for the shadow and the tail around what a page shows.
pub const MARGIN: f64 = 40.;

pub enum Heard {
    Ask(Ask),
    /// The process with this number has ended.
    Gone(u32),
}

/// A window with a web page, seen from the goose.
pub struct Pane {
    out: Box<dyn Write>,
    pub pid: u32,
    /// The page listens.
    ready: bool,
    shown: Option<Value>,
    /// What the page takes, without the margin.
    pub size: Option<Size>,
    place: Option<Place>,
    /// The page without the margin, seen from the goose, while the window is up.
    spot: Option<Rect>,
    through: bool,
    /// A button is down in the window, which keeps every click until it is up.
    pub held: bool,
    /// Somebody called for the window, and it has not said yet that it came.
    pub called: bool,
    /// Nobody called for the window, so whoever is typing elsewhere keeps the focus.
    unasked: bool,
    /// When the window came up by itself, until the pointer has left it.
    surprise: Option<Instant>,
    since: Instant,
}

impl Pane {
    pub fn open(program: &Program, kind: Kind, title: String, settings: Value, ear: impl Fn(Heard) + Send + 'static) -> io::Result<Self> {
        let mut child =
            Command::new(program.file()).args(["--window", kind.name()]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let (out, said) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let pid = child.id();
        let mut pane = Self::new(Box::new(out), pid);
        thread::spawn(move || {
            for line in BufReader::new(said).lines().map_while(Result::ok) {
                if let Ok(ask) = serde_json::from_str(&line) {
                    ear(Heard::Ask(ask));
                }
            }
            let _ = child.wait();
            ear(Heard::Gone(pid));
        });
        // The others wait until they have something to show.
        if kind == Kind::Settings {
            pane.let_forward();
        }
        pane.tell(&Order::Open { title, settings });
        Ok(pane)
    }

    fn new(out: Box<dyn Write>, pid: u32) -> Self {
        Self {
            out,
            pid,
            ready: false,
            shown: None,
            size: None,
            place: None,
            spot: None,
            through: false,
            held: false,
            called: false,
            unasked: false,
            surprise: None,
            since: Instant::now(),
        }
    }

    pub fn tell(&mut self, order: &Order) {
        let mut line = serde_json::to_vec(order).expect("orders are plain data");
        line.push(b'\n');
        // A window that has just closed says so itself.
        let _ = self.out.write_all(&line).and_then(|()| self.out.flush());
    }

    /// Lets the page show this. It answers with the size that takes. Whether it came unasked counts until the window
    /// is put away.
    pub fn show(&mut self, props: Value, unasked: bool) {
        if self.shown.as_ref() == Some(&props) {
            return;
        }
        if self.shown.is_none() {
            self.size = None;
            self.unasked = unasked;
        }
        self.shown = Some(props);
        self.say();
    }

    pub fn ready(&mut self) {
        self.ready = true;
        self.say();
    }

    fn say(&mut self) {
        if self.ready {
            let payload = self.shown.clone().unwrap_or_default();
            self.tell(&Order::Event { name: "show".into(), payload });
        }
    }

    /// Puts the content at a point of the screen, whose own corner and scale are given.
    pub fn put(&mut self, at: Point, corner: Point, scale: f64) {
        let Some(size) = self.size.filter(|_| self.shown.is_some()) else { return };
        let spot = Rect::from_origin_size(at, size);
        self.spot = Some(spot);
        let window = spot.inset(MARGIN).scale_from_origin(scale) + corner.to_vec2();
        let place = Place {
            x: window.x0.round() as i32,
            y: window.y0.round() as i32,
            width: window.width().ceil() as u32,
            height: window.height().ceil() as u32,
            scale,
        };
        if self.place == Some(place) {
            return;
        }
        let focus = !self.unasked;
        if self.place.replace(place).is_none() {
            if focus {
                self.let_forward();
            } else {
                self.surprise = Some(Instant::now());
            }
        }
        self.tell(&Order::Place { at: place, focus });
    }

    /// The margin is not to be seen, so clicks there go to whatever lies below.
    pub fn follow(&mut self, pointer: Point) {
        let Some(spot) = self.spot else { return };
        let inside = spot.contains(pointer);
        self.surprise = self.surprise.filter(|since| inside && since.elapsed() < SURPRISE);
        let through = !self.held && (!inside || self.surprise.is_some());
        if self.through != through {
            self.through = through;
            self.tell(&Order::LetThrough(through));
        }
    }

    pub fn front(&mut self) {
        self.called = true;
        self.let_forward();
        self.tell(&Order::Front);
    }

    /// Windows gives the focus only to those the program with the last click vouches for.
    fn let_forward(&self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(self.pid);
        }
    }

    pub fn hide(&mut self) {
        if self.shown.take().is_none() {
            return;
        }
        self.since = Instant::now();
        self.step_aside();
        // What the page builds anew the next time takes the focus by itself.
        self.say();
    }

    /// Takes the window off the screen until it is put somewhere again, without a word to the page, which would
    /// lose what somebody was writing there.
    pub fn step_aside(&mut self) {
        self.held = false;
        self.spot = None;
        self.surprise = None;
        self.unasked = true;
        if self.place.take().is_some() {
            self.tell(&Order::Hide);
        }
    }

    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    pub fn is_forgotten(&self) -> bool {
        !self.is_shown() && self.since.elapsed() > KEPT
    }
}

/// Takes out the window whose process has ended, unless it was thrown out before and another has its place.
pub fn let_go(panes: &mut HashMap<Kind, Pane>, kind: Kind, pid: u32) -> Option<Pane> {
    panes.get(&kind).filter(|pane| pane.pid == pid)?;
    panes.remove(&kind)
}

/// The file this program runs from, told apart by what a rename leaves as it is.
pub struct Program {
    path: PathBuf,
    mark: (SystemTime, u64),
}

impl Program {
    pub fn at(path: PathBuf) -> io::Result<Self> {
        Ok(Self { mark: mark(&path)?, path })
    }

    fn file(&self) -> PathBuf {
        // Once an update has taken the place of the running program, the windows still have to match it.
        let old = update::stepped_aside(&self.path);
        if mark(&old).is_ok_and(|mark| mark == self.mark) { old } else { self.path.clone() }
    }
}

fn mark(file: &Path) -> io::Result<(SystemTime, u64)> {
    let about = fs::metadata(file)?;
    Ok((about.modified()?, about.len()))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;

    #[derive(Clone, Default)]
    struct Paper(Arc<Mutex<Vec<u8>>>);

    impl Write for Paper {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Paper {
        fn read(&self) -> Vec<Order> {
            let text = std::mem::take(&mut *self.0.lock().unwrap());
            text.lines().map(|line| serde_json::from_str(&line.unwrap()).unwrap()).collect()
        }
    }

    fn pane() -> (Pane, Paper) {
        let paper = Paper::default();
        (Pane::new(Box::new(paper.clone()), 0), paper)
    }

    #[test]
    fn windows_come_from_the_file_that_runs() {
        let dir = std::env::temp_dir().join(format!("goose-program-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (path, old) = (dir.join("goose.exe"), dir.join("goose.exe.old"));
        fs::write(&path, "second").unwrap();
        fs::write(&old, "first").unwrap();
        let program = Program::at(path.clone()).unwrap();
        assert_eq!(program.file(), path);
        fs::rename(&path, &old).unwrap();
        fs::write(&path, "the third").unwrap();
        assert_eq!(program.file(), old);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_app_that_stepped_aside_still_opens_its_own_windows() {
        let dir = std::env::temp_dir().join(format!("goose-app-{}", std::process::id()));
        let (app, old) = (dir.join("Goose.app"), dir.join("Goose.app.old"));
        let inside = Path::new("Contents/MacOS/goose");
        let write = |text| {
            fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            fs::write(app.join(inside), text).unwrap();
        };
        write("first");
        let program = Program::at(app.join(inside)).unwrap();
        fs::rename(&app, &old).unwrap();
        write("the second");
        assert_eq!(program.file(), old.join(inside));
        fs::remove_dir_all(dir).unwrap();
    }

    fn show(payload: Value) -> Order {
        Order::Event { name: "show".into(), payload }
    }

    #[test]
    fn a_page_hears_what_to_show_once_it_listens() {
        let (mut pane, paper) = pane();
        pane.show(json!({ "phase": "ask" }), false);
        pane.show(json!({ "phase": "work" }), false);
        assert_eq!(paper.read(), []);
        pane.ready();
        pane.show(json!({ "phase": "work" }), false);
        assert_eq!(paper.read(), [show(json!({ "phase": "work" }))]);
    }

    #[test]
    fn a_window_appears_when_its_size_is_known() {
        let (mut pane, paper) = pane();
        pane.ready();
        pane.show(json!(1), false);
        paper.read();
        let put = |pane: &mut Pane| pane.put(Point::new(100., 50.), Point::new(1920., 0.), 1.5);
        put(&mut pane);
        assert_eq!(paper.read(), []);
        pane.size = Some(Size::new(360., 200.));
        put(&mut pane);
        put(&mut pane);
        assert_eq!(paper.read(), [Order::Place { at: Place { x: 2010, y: 15, width: 660, height: 420, scale: 1.5 }, focus: true }]);
        pane.hide();
        put(&mut pane);
        assert_eq!(paper.read(), [Order::Hide, show(Value::Null)]);
        pane.hide();
        assert_eq!(paper.read(), []);
    }

    #[test]
    fn a_page_that_steps_aside_keeps_what_was_written_on_it() {
        let (mut pane, paper) = pane();
        pane.ready();
        pane.show(json!(1), false);
        pane.size = Some(Size::new(360., 200.));
        let put = |pane: &mut Pane| pane.put(Point::new(100., 50.), Point::ZERO, 1.);
        put(&mut pane);
        paper.read();
        pane.step_aside();
        pane.since -= KEPT + SURPRISE;
        assert_eq!(paper.read(), [Order::Hide]);
        assert!(!pane.is_forgotten());
        put(&mut pane);
        assert!(matches!(paper.read()[..], [Order::Place { focus: false, .. }]));
    }

    #[test]
    fn a_window_that_ends_late_leaves_the_next_one_alone() {
        let with_pid = |pid| Pane::new(Box::new(Paper::default()), pid);
        let mut panes = HashMap::from([(Kind::Panel, with_pid(2))]);
        assert!(let_go(&mut panes, Kind::Panel, 1).is_none());
        assert!(let_go(&mut panes, Kind::Menu, 2).is_none());
        assert!(let_go(&mut panes, Kind::Panel, 2).is_some());
        assert!(panes.is_empty());
    }

    #[test]
    fn a_window_that_was_ending_when_somebody_called_for_it_says_so() {
        let mut pane = pane().0;
        assert!(!pane.called);
        pane.front();
        let mut panes = HashMap::from([(Kind::Settings, pane)]);
        assert!(let_go(&mut panes, Kind::Settings, 0).is_some_and(|pane| pane.called));
    }

    #[test]
    fn a_window_that_comes_by_itself_leaves_the_focus_where_it_is() {
        let (mut pane, paper) = pane();
        pane.show(json!(1), true);
        pane.show(json!(2), false);
        pane.size = Some(Size::new(360., 200.));
        pane.put(Point::new(100., 50.), Point::ZERO, 1.);
        assert!(matches!(paper.read()[..], [Order::Place { focus: false, .. }]));
        pane.hide();
        paper.read();
        pane.show(json!(1), false);
        pane.size = Some(Size::new(360., 200.));
        pane.put(Point::new(100., 50.), Point::ZERO, 1.);
        assert!(matches!(paper.read()[..], [Order::Place { focus: true, .. }]));
    }

    #[test]
    fn a_window_that_comes_up_under_the_pointer_takes_no_click_meant_for_another() {
        let (inside, outside) = (Point::new(150., 100.), Point::new(150., 300.));
        let up = |unasked| {
            let (mut pane, paper) = pane();
            pane.show(json!(1), unasked);
            pane.size = Some(Size::new(360., 200.));
            pane.put(Point::new(100., 50.), Point::ZERO, 1.);
            paper.read();
            (pane, paper)
        };
        let (mut pane, paper) = up(true);
        pane.follow(inside);
        assert_eq!(paper.read(), [Order::LetThrough(true)]);
        pane.follow(outside);
        pane.follow(inside);
        assert_eq!(paper.read(), [Order::LetThrough(false)]);

        let (mut pane, paper) = up(true);
        pane.follow(inside);
        pane.surprise = pane.surprise.map(|since| since - SURPRISE);
        pane.follow(inside);
        assert_eq!(paper.read(), [Order::LetThrough(true), Order::LetThrough(false)]);

        let (mut pane, paper) = up(false);
        pane.follow(inside);
        assert_eq!(paper.read(), []);
    }

    #[test]
    fn clicks_beside_the_page_go_through_the_margin() {
        let (mut pane, paper) = pane();
        pane.show(json!(1), false);
        pane.size = Some(Size::new(360., 200.));
        pane.put(Point::new(100., 50.), Point::ZERO, 1.);
        paper.read();
        pane.follow(Point::new(150., 260.));
        pane.follow(Point::new(150., 270.));
        assert_eq!(paper.read(), [Order::LetThrough(true)]);
        pane.follow(Point::new(150., 240.));
        assert_eq!(paper.read(), [Order::LetThrough(false)]);
        pane.held = true;
        pane.follow(Point::new(150., 300.));
        assert_eq!(paper.read(), []);
        pane.held = false;
        pane.follow(Point::new(150., 300.));
        assert_eq!(paper.read(), [Order::LetThrough(true)]);
    }
}
