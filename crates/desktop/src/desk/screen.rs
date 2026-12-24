use goose_core::kurbo::Rect;

use crate::paint::Pixels;

/// Copies a part of the desktop, given in pixels.
#[cfg(windows)]
pub fn copy(place: Rect) -> Option<Pixels> {
    use std::ptr::null_mut;

    use windows_sys::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SRCCOPY, SelectObject,
    };

    let [x, y, w, h] = [place.x0, place.y0, place.width(), place.height()].map(|v| v as i32);
    let mut colors = vec![[0; 4]; (w * h) as usize];
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Negative for a picture that starts at the top.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let copied = unsafe {
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let before = SelectObject(memory, bitmap);
        let drawn = BitBlt(memory, 0, 0, w, h, screen, x, y, SRCCOPY) != 0;
        SelectObject(memory, before);
        let rows = GetDIBits(memory, bitmap, 0, h as u32, colors.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        drawn && rows == h
    };
    for color in &mut colors {
        color.swap(0, 2);
        color[3] = 255;
    }
    copied.then_some(Pixels { width: w as u32, height: h as u32, colors })
}

// A Mac and Wayland ask the user before an app may look at the screen, and a prank is not worth that question.
#[cfg(not(windows))]
pub fn copy(_: Rect) -> Option<Pixels> {
    None
}
