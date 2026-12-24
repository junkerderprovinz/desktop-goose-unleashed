#[cfg(target_os = "linux")]
use super::xsettings;

/// Whether the user asked the system for less motion.
#[cfg(windows)]
pub fn is_wanted() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};

    let mut lively = 1;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut lively).cast(), 0) };
    lively == 0
}

#[cfg(target_os = "macos")]
pub fn is_wanted() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(target_os = "linux")]
pub fn is_wanted() -> bool {
    super::front::shared_settings().is_some_and(|all| xsettings::value(&all, "Gtk/EnableAnimations") == Some(&[0; 4]))
}
