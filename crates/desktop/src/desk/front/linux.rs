//! Asks the window manager over X11, which also knows the windows XWayland shows on Wayland.

use std::sync::OnceLock;

use goose_core::kurbo::{Point, Rect};
use x11rb::connection::Connection;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ClipOrdering, ConnectionExt, EventMask, PropMode, Rectangle, Window};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{comes_from_a_game_store, covers};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_WM_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_SKIP_PAGER,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _XSETTINGS_S0,
        _XSETTINGS_SETTINGS,
    }
}

struct Display {
    link: RustConnection,
    root: Window,
    atoms: Atoms,
}

fn display() -> Option<&'static Display> {
    static DISPLAY: OnceLock<Option<Display>> = OnceLock::new();
    DISPLAY
        .get_or_init(|| {
            let (link, screen) = x11rb::connect(None).ok()?;
            let root = link.setup().roots[screen].root;
            let atoms = Atoms::new(&link).ok()?.reply().ok()?;
            Some(Display { link, root, atoms })
        })
        .as_ref()
}

impl Display {
    fn values(&self, window: Window, name: Atom) -> Vec<u32> {
        let reply = self.link.get_property(false, window, name, AtomEnum::ANY, 0, 1024).ok().and_then(|c| c.reply().ok());
        reply.and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }

    /// Many window managers do not call a window hidden that is only on another virtual desktop.
    fn is_shown(&self, window: Window) -> bool {
        let here = is_on(&self.values(window, self.atoms._NET_WM_DESKTOP), &self.values(self.root, self.atoms._NET_CURRENT_DESKTOP));
        here && !self.values(window, self.atoms._NET_WM_STATE).contains(&self.atoms._NET_WM_STATE_HIDDEN)
    }

    /// Both names of a window, each with a zero behind it.
    fn names(&self, window: Window) -> Vec<u8> {
        let class = self.link.get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).ok().and_then(|c| c.reply().ok());
        class.map(|class| class.value).unwrap_or_default()
    }

    /// Asks the window manager as a pager would, whose wishes it follows.
    fn request(&self, event: ClientMessageEvent) {
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        let _ = self.link.send_event(false, self.root, mask, event);
        let _ = self.link.flush();
    }
}

/// Whether a window of this desktop is to be seen while that one is. Not every window manager has several of them.
fn is_on(own: &[u32], current: &[u32]) -> bool {
    const ALL: u32 = u32::MAX;
    own.first().zip(current.first()).is_none_or(|(own, current)| own == current || *own == ALL)
}

/// GTK writes one of the names with a capital letter.
fn is_our_name(class: &[u8]) -> bool {
    class.split(|byte| *byte == 0).any(|name| name.eq_ignore_ascii_case(b"desktop-goose-unleashed"))
}

/// Windows games run inside Wine, where only the name of the window tells the game.
fn is_game_name(class: &[u8]) -> bool {
    class.split(|byte| *byte == 0).any(|name| name.starts_with(b"steam_app_") || name == b"gamescope")
}

pub fn front(ours: &[u32]) -> Option<u64> {
    let d = display()?;
    let window = *d.values(d.root, d.atoms._NET_ACTIVE_WINDOW).first()?;
    let kinds = d.values(window, d.atoms._NET_WM_WINDOW_TYPE);
    let shell = kinds.contains(&d.atoms._NET_WM_WINDOW_TYPE_DESKTOP) || kinds.contains(&d.atoms._NET_WM_WINDOW_TYPE_DOCK);
    // Every Flatpak counts its processes from one, so the number alone could be that of a stranger.
    let ours = d.values(window, d.atoms._NET_WM_PID).iter().any(|owner| ours.contains(owner)) && is_our_name(&d.names(window));
    (window != 0 && !shell && !ours).then_some(window.into())
}

pub fn rect(id: u64) -> Option<Rect> {
    let d = display()?;
    let window = id as Window;
    let size = d.link.get_geometry(window).ok()?.reply().ok()?;
    let at = d.link.translate_coordinates(window, d.root, 0, 0).ok()?.reply().ok()?;
    let frame = d.values(window, d.atoms._NET_FRAME_EXTENTS);
    let [left, right, top, bottom] = frame.try_into().unwrap_or([0; 4]).map(f64::from);
    let (x, y) = (f64::from(at.dst_x), f64::from(at.dst_y));
    Some(Rect::new(x - left, y - top, x + f64::from(size.width) + right, y + f64::from(size.height) + bottom))
}

pub fn maximized(id: u64) -> bool {
    display().is_some_and(|d| {
        let state = d.values(id as Window, d.atoms._NET_WM_STATE);
        [d.atoms._NET_WM_STATE_FULLSCREEN, d.atoms._NET_WM_STATE_MAXIMIZED_HORZ, d.atoms._NET_WM_STATE_MAXIMIZED_VERT]
            .iter()
            .any(|s| state.contains(s))
    })
}

pub fn shown() -> Vec<u64> {
    let Some(d) = display() else { return Vec::new() };
    let windows = d.values(d.root, d.atoms._NET_CLIENT_LIST).into_iter();
    windows.filter(|window| d.is_shown(*window)).map(u64::from).collect()
}

pub fn is_game(id: u64) -> bool {
    let Some(d) = display() else { return false };
    let window = id as Window;
    let program =
        |owner: &u32| std::fs::read_link(format!("/proc/{owner}/exe")).is_ok_and(|path| comes_from_a_game_store(&path.to_string_lossy()));
    is_game_name(&d.names(window)) || d.values(window, d.atoms._NET_WM_PID).first().is_some_and(program)
}

pub fn full_screen(id: u64, screen: Rect) -> bool {
    display().is_some_and(|d| {
        let window = id as Window;
        d.values(window, d.atoms._NET_WM_STATE).contains(&d.atoms._NET_WM_STATE_FULLSCREEN)
            && d.is_shown(window)
            && rect(id).is_some_and(|rect| covers(rect, screen))
    })
}

pub fn shift(id: u64, x: i32) {
    // The upper left corner stays the anchor, only x is given, and a pager is asking.
    const FLAGS: u32 = 1 | 1 << 8 | 2 << 12;
    let Some(d) = display() else { return };
    d.request(ClientMessageEvent::new(32, id as Window, d.atoms._NET_MOVERESIZE_WINDOW, [FLAGS, x as u32, 0, 0, 0]));
}

/// Brings a window of ours to the front and gives it the keyboard.
pub fn activate(window: u32) {
    const PAGER: u32 = 2;
    let Some(d) = display() else { return };
    d.request(ClientMessageEvent::new(32, window, d.atoms._NET_ACTIVE_WINDOW, [PAGER, 0, 0, 0, 0]));
}

pub fn pointer() -> Option<Point> {
    let d = display()?;
    let at = d.link.query_pointer(d.root).ok()?.reply().ok()?;
    Some(Point::new(at.root_x.into(), at.root_y.into()))
}

/// How many milliseconds ago somebody last used the keyboard or the pointer.
pub fn idle() -> Option<f64> {
    let d = display()?;
    let info = d.link.screensaver_query_info(d.root).ok()?.reply().ok()?;
    Some(info.ms_since_user_input.into())
}

/// The settings a desktop shares with every GTK program, packed as the XSETTINGS protocol describes.
pub fn shared_settings() -> Option<Vec<u8>> {
    let d = display()?;
    let owner = d.link.get_selection_owner(d.atoms._XSETTINGS_S0).ok()?.reply().ok()?.owner;
    let all = d.link.get_property(false, owner, d.atoms._XSETTINGS_SETTINGS, AtomEnum::ANY, 0, u32::MAX).ok()?;
    Some(all.reply().ok()?.value)
}

/// Keeps a window above all others, out of the lists of the desktop and away from the keyboard. This has to
/// happen before it is shown, after that only the window manager may change it.
pub fn stand_apart(window: u32) {
    let Some(d) = display() else { return };
    let state = [d.atoms._NET_WM_STATE_ABOVE, d.atoms._NET_WM_STATE_SKIP_TASKBAR, d.atoms._NET_WM_STATE_SKIP_PAGER];
    let _ = d.link.change_property32(PropMode::APPEND, window, d.atoms._NET_WM_STATE, AtomEnum::ATOM, &state);
    // The first number says that only the second one counts, which is whether the window wants the keyboard.
    let hints = [1, 0, 0, 0, 0, 0, 0, 0, 0];
    let _ = d.link.change_property32(PropMode::REPLACE, window, AtomEnum::WM_HINTS, AtomEnum::WM_HINTS, &hints);
    let _ = d.link.flush();
}

/// Only these boxes of a window take clicks. That holds without knowing where the pointer is, which Wayland
/// tells late or not at all.
pub fn take(window: u32, boxes: &[Rect]) {
    cut(window, SK::INPUT, boxes);
}

/// A window exists only on these boxes. The next frame comes over another connection, so this waits until the
/// server is done.
pub fn shape(window: u32, boxes: &[Rect]) {
    cut(window, SK::BOUNDING, boxes);
    if let Some(d) = display() {
        let _ = d.link.sync();
    }
}

fn cut(window: u32, kind: SK, boxes: &[Rect]) {
    let Some(d) = display() else { return };
    let boxes: Vec<Rectangle> = boxes
        .iter()
        .map(|area| area.expand())
        .map(|area| Rectangle { x: area.x0 as i16, y: area.y0 as i16, width: area.width() as u16, height: area.height() as u16 })
        .collect();
    let _ = d.link.shape_rectangles(SO::SET, kind, ClipOrdering::UNSORTED, window, 0, 0, &boxes);
    let _ = d.link.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_windows_are_known_by_either_name() {
        assert!(is_our_name(b"desktop-goose-unleashed\0Desktop-goose-unleashed\0"));
        assert!(!is_our_name(b"Navigator\0firefox\0"));
        assert!(!is_our_name(b""));
    }

    #[test]
    fn a_windows_game_is_known_by_its_window() {
        assert!(is_game_name(b"steam_app_1091500\0steam_app_1091500\0"));
        assert!(!is_game_name(b"steam\0steam\0"));
    }

    #[test]
    fn a_window_on_another_desktop_is_not_to_be_seen() {
        assert!(is_on(&[1], &[1]));
        assert!(is_on(&[u32::MAX], &[1]));
        assert!(!is_on(&[2], &[1]));
        assert!(is_on(&[], &[1]) && is_on(&[2], &[]));
    }
}
