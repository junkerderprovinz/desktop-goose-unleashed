use crate::Rect;

pub fn front() -> Option<i64> {
    None
}

pub fn rect(_: i64) -> Option<Rect> {
    None
}

pub fn maximized(_: i64) -> bool {
    false
}

pub fn full_screen(_: i64, _: &Rect) -> bool {
    false
}

pub fn shift(_: i64, _: i32) {}
