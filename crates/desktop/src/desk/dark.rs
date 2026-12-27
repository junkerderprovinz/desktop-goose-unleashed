use winit::window::{Theme, Window};

/// Whether the system prefers dark windows.
pub fn is_wanted(window: &Window) -> bool {
    window.theme().map_or_else(is_named_dark, |theme| theme == Theme::Dark)
}

/// On X only the portal of the desktop and the name of the theme tell.
#[cfg(target_os = "linux")]
fn is_named_dark() -> bool {
    let all = super::front::shared_settings();
    is_dark(portal::scheme(), all.as_deref().and_then(|all| super::xsettings::value(all, "Net/ThemeName")))
}

/// The portal says 1 for dark, 2 for light and 0 when it is up to the theme.
#[cfg(any(target_os = "linux", test))]
fn is_dark(scheme: u32, theme: Option<&[u8]>) -> bool {
    match scheme {
        1 => true,
        2 => false,
        _ => theme.is_some_and(|name| name.to_ascii_lowercase().ends_with(b"-dark")),
    }
}

#[cfg(not(target_os = "linux"))]
fn is_named_dark() -> bool {
    false
}

#[cfg(target_os = "linux")]
mod portal {
    use std::sync::Once;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::thread;
    use std::time::Duration;

    use gtk::gio::{BusType, Cancellable, DBusCallFlags, bus_get_sync};
    use gtk::glib::prelude::ToVariant;

    /// What the portal said last. It can take seconds to answer, so a thread of its own asks.
    pub fn scheme() -> u32 {
        static SCHEME: AtomicU32 = AtomicU32::new(0);
        static ASKING: Once = Once::new();
        ASKING.call_once(|| {
            thread::spawn(|| {
                loop {
                    SCHEME.store(ask().unwrap_or_default(), Relaxed);
                    thread::sleep(Duration::from_secs(5));
                }
            });
        });
        SCHEME.load(Relaxed)
    }

    fn ask() -> Option<u32> {
        let bus = bus_get_sync(BusType::Session, Cancellable::NONE).ok()?;
        let wanted = ("org.freedesktop.appearance", "color-scheme").to_variant();
        let answer = bus.call_sync(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
            "Read",
            Some(&wanted),
            None,
            DBusCallFlags::NONE,
            -1,
            Cancellable::NONE,
        );
        // This call wraps the number twice.
        answer.ok()?.child_value(0).as_variant()?.as_variant()?.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dark_theme_is_known_by_its_name() {
        let named = |name: &str| is_dark(0, Some(name.as_bytes()));
        assert!(named("Adwaita-dark"));
        assert!(named("Breeze-Dark"));
        assert!(!named("Breeze"));
        assert!(!is_dark(0, None));
    }

    #[test]
    fn the_portal_comes_before_the_name_of_the_theme() {
        assert!(is_dark(1, Some(b"Adwaita")));
        assert!(!is_dark(2, Some(b"Adwaita-dark")));
    }
}
