use goose_core::kurbo::Point;

/// Where the pointer is on the desktop, in pixels. A Mac counts in points, `scale` pixels each.
#[cfg(windows)]
pub fn place(_scale: f64) -> Option<Point> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let mut at = POINT { x: 0, y: 0 };
    let found = unsafe { GetCursorPos(&mut at) } != 0;
    found.then(|| Point::new(at.x.into(), at.y.into()))
}

#[cfg(target_os = "macos")]
pub fn place(scale: f64) -> Option<Point> {
    use objc2_core_graphics::CGEvent;

    let at = CGEvent::location(CGEvent::new(None).as_deref());
    Some(Point::new(at.x * scale, at.y * scale))
}

#[cfg(target_os = "linux")]
pub fn place(_scale: f64) -> Option<Point> {
    super::front::pointer()
}

/// How many milliseconds ago somebody last typed or moved the pointer, in whatever window.
#[cfg(windows)]
pub fn idle() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let found = unsafe { GetLastInputInfo(&mut last) } != 0;
    // Both count from the start of the computer and begin again after 49 days.
    found.then(|| unsafe { GetTickCount() }.wrapping_sub(last.dwTime).into())
}

#[cfg(target_os = "macos")]
pub fn idle() -> Option<f64> {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

    const ANY: CGEventType = CGEventType(u32::MAX);
    Some(CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, ANY) * 1000.)
}

/// Under Wayland only the windows of XWayland would count.
#[cfg(target_os = "linux")]
pub fn idle() -> Option<f64> {
    if super::is_wayland() { None } else { super::front::idle() }
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn the_last_input_was_some_time_since_the_computer_started() {
        let since_start = f64::from(unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() });
        assert!((0. ..=since_start + 1000.).contains(&super::idle().unwrap()));
    }
}
