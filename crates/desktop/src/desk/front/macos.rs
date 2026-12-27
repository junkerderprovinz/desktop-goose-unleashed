use goose_core::kurbo::Rect;

pub fn front(_: &[u32]) -> Option<u64> {
    None
}

pub fn rect(_: u64) -> Option<Rect> {
    None
}

pub fn maximized(_: u64) -> bool {
    false
}

pub fn full_screen(_: u64, _: Rect) -> bool {
    false
}

pub fn shown() -> Vec<u64> {
    Vec::new()
}

pub fn is_game(_: u64) -> bool {
    false
}

pub fn shift(_: u64, _: i32) {}
