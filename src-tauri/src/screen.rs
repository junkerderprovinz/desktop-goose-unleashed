use tauri::ipc::Response;
use tauri::WebviewWindow;

/// The screen behind the overlay: its width in pixels as four bytes, then the pixels as RGBA.
#[tauri::command(async)]
#[cfg(windows)]
pub fn screenshot(window: WebviewWindow) -> Result<Response, String> {
    let (at, size) = window
        .outer_position()
        .and_then(|at| Ok((at, window.outer_size()?)))
        .map_err(|e| e.to_string())?;
    // Kept out of the picture, or the goose would be in it a second time. The desktop needs a frame to notice.
    window.set_content_protected(true).map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_millis(60));
    let pixels = copy(at.x, at.y, size.width as i32, size.height as i32);
    let _ = window.set_content_protected(false);
    let mut picture = size.width.to_le_bytes().to_vec();
    picture.extend(pixels.ok_or("the screen could not be copied")?);
    Ok(Response::new(picture))
}

// A Mac and Wayland ask the user before an app may look at the screen, and a prank is not worth that question.
#[tauri::command]
#[cfg(not(windows))]
pub fn screenshot(_window: WebviewWindow) -> Result<Response, String> {
    Err("only on Windows".into())
}

#[cfg(windows)]
fn copy(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SelectObject, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SRCCOPY,
    };

    let mut pixels = vec![0u8; w as usize * h as usize * 4];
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
        let rows = GetDIBits(memory, bitmap, 0, h as u32, pixels.as_mut_ptr().cast(), &mut info, DIB_RGB_COLORS);
        DeleteObject(bitmap);
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        drawn && rows == h
    };
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        pixel[3] = 255;
    }
    copied.then_some(pixels)
}
