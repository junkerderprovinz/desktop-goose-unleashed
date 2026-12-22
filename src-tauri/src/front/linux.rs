//! Asks the window manager over X11, which also knows the windows XWayland shows on Wayland.

use std::sync::OnceLock;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, Window};
use x11rb::rust_connection::RustConnection;

use crate::Rect;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_FRAME_EXTENTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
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
        let reply = self.link.get_property(false, window, name, AtomEnum::ANY, 0, 64).ok().and_then(|c| c.reply().ok());
        reply.and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }

    fn has(&self, window: Window, name: Atom, value: Atom) -> bool {
        self.values(window, name).contains(&value)
    }
}

pub fn front() -> Option<i64> {
    let d = display()?;
    let window = *d.values(d.root, d.atoms._NET_ACTIVE_WINDOW).first()?;
    let kinds = d.values(window, d.atoms._NET_WM_WINDOW_TYPE);
    let shell = kinds.contains(&d.atoms._NET_WM_WINDOW_TYPE_DESKTOP) || kinds.contains(&d.atoms._NET_WM_WINDOW_TYPE_DOCK);
    let ours = d.has(window, d.atoms._NET_WM_PID, std::process::id());
    (window != 0 && !shell && !ours).then_some(window.into())
}

pub fn rect(id: i64) -> Option<Rect> {
    let d = display()?;
    let window = id as Window;
    let size = d.link.get_geometry(window).ok()?.reply().ok()?;
    let at = d.link.translate_coordinates(window, d.root, 0, 0).ok()?.reply().ok()?;
    let frame = d.values(window, d.atoms._NET_FRAME_EXTENTS);
    let [left, right, top, bottom] = frame.try_into().unwrap_or([0; 4]).map(f64::from);
    Some(Rect {
        x: f64::from(at.dst_x) - left,
        y: f64::from(at.dst_y) - top,
        w: f64::from(size.width) + left + right,
        h: f64::from(size.height) + top + bottom,
    })
}

pub fn maximized(id: i64) -> bool {
    display().is_some_and(|d| {
        let state = d.values(id as Window, d.atoms._NET_WM_STATE);
        [d.atoms._NET_WM_STATE_FULLSCREEN, d.atoms._NET_WM_STATE_MAXIMIZED_HORZ, d.atoms._NET_WM_STATE_MAXIMIZED_VERT]
            .iter()
            .any(|s| state.contains(s))
    })
}

pub fn full_screen(id: i64, screen: &Rect) -> bool {
    display().is_some_and(|d| {
        let state = d.values(id as Window, d.atoms._NET_WM_STATE);
        state.contains(&d.atoms._NET_WM_STATE_FULLSCREEN)
            && !state.contains(&d.atoms._NET_WM_STATE_HIDDEN)
            && rect(id).is_some_and(|r| r.covers(screen))
    })
}

pub fn shift(id: i64, x: i32) {
    // The upper left corner stays the anchor, only x is given, and a pager is asking.
    const FLAGS: u32 = 1 | 1 << 8 | 2 << 12;
    let Some(d) = display() else { return };
    let event = ClientMessageEvent::new(32, id as Window, d.atoms._NET_MOVERESIZE_WINDOW, [FLAGS, x as u32, 0, 0, 0]);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    let _ = d.link.send_event(false, d.root, mask, event);
    let _ = d.link.flush();
}
