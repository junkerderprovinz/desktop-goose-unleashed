use winit::window::{Theme, Window};

/// Whether the system prefers dark windows.
pub fn is_wanted(window: &Window) -> bool {
    window.theme().map_or_else(is_named_dark, |theme| theme == Theme::Dark)
}

/// On X only the name of the theme tells.
#[cfg(target_os = "linux")]
fn is_named_dark() -> bool {
    let all = super::front::shared_settings();
    all.as_deref().and_then(|all| super::xsettings::value(all, "Net/ThemeName")).is_some_and(|name| name.ends_with(b"-dark"))
}

#[cfg(not(target_os = "linux"))]
fn is_named_dark() -> bool {
    false
}
