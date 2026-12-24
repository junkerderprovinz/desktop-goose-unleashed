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
