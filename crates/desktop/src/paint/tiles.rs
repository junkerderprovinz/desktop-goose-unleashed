//! The parts of the screen that something is drawn on, as tiles of a grid. Tiles change far less often than
//! the drawing itself does.

use std::collections::BTreeSet;

use goose_core::kurbo::{Rect, Size};

const SIDE: f64 = 128.;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tiles {
    /// By row and column.
    taken: BTreeSet<(i32, i32)>,
}

impl Tiles {
    /// Takes every tile of the screen that the area touches.
    pub fn cover(&mut self, area: Rect, screen: Size) {
        let area = area.intersect(screen.to_rect());
        if area.is_zero_area() {
            return;
        }
        let first = |at: f64| (at / SIDE).floor() as i32;
        let end = |at: f64| (at / SIDE).ceil() as i32;
        for row in first(area.y0)..end(area.y1) {
            self.taken.extend((first(area.x0)..end(area.x1)).map(|column| (row, column)));
        }
    }

    pub fn add(&mut self, others: &Self) {
        self.taken.extend(&others.taken);
    }

    /// One box for each run of tiles in a row.
    pub fn boxes(&self) -> Vec<Rect> {
        let mut boxes: Vec<Rect> = vec![];
        for &(row, column) in &self.taken {
            let (x, y) = (f64::from(column) * SIDE, f64::from(row) * SIDE);
            match boxes.last_mut().filter(|last| last.y0 == y && last.x1 == x) {
                Some(last) => last.x1 += SIDE,
                None => boxes.push(Rect::new(x, y, x + SIDE, y + SIDE)),
            }
        }
        boxes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Size = Size::new(1000., 600.);

    fn covered(areas: &[Rect]) -> Vec<Rect> {
        let mut tiles = Tiles::default();
        areas.iter().for_each(|area| tiles.cover(*area, SCREEN));
        tiles.boxes()
    }

    #[test]
    fn every_tile_an_area_touches_is_taken() {
        assert_eq!(covered(&[Rect::new(120., 10., 260., 20.)]), [Rect::new(0., 0., 384., 128.)]);
        assert_eq!(covered(&[Rect::new(0., 0., 128., 129.)]), [Rect::new(0., 0., 128., 128.), Rect::new(0., 128., 128., 256.)]);
    }

    #[test]
    fn areas_apart_stay_apart() {
        let boxes = covered(&[Rect::new(1., 1., 2., 2.), Rect::new(300., 1., 301., 2.)]);
        assert_eq!(boxes, [Rect::new(0., 0., 128., 128.), Rect::new(256., 0., 384., 128.)]);
    }

    #[test]
    fn nothing_beside_the_screen_is_taken() {
        assert_eq!(covered(&[Rect::new(-500., 0., -10., 50.), Rect::new(0., 600., 50., 700.)]), []);
        assert_eq!(covered(&[Rect::new(-1e9, 0., 1e9, 50.)]), [Rect::new(0., 0., 1024., 128.)]);
    }
}
