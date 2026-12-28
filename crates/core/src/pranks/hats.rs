//! What they wear, and where it sits on every picture of them.

use kurbo::{Affine, Point, Rect, Vec2};

use super::loot;
use crate::canvas::{Canvas, Group, Picture};
use crate::raccoon::Stance;
use crate::settings::Helper;
use crate::world::World;

/// The top of her head as x, y and tilt, in every cell of the sheet by row and column.
#[rustfmt::skip]
const HEADS: [[[f64; 3]; 8]; 10] = [
    [[71.5, 7., 1.], [71.5, 10., 0.], [70.5, 7.5, 0.], [68., 5.5, 0.], [66.5, 6., 0.], [65.5, 8., 0.], [67., 6.5, 0.], [69.5, 6., 0.]],
    [[110., 55., 36.], [110., 58., 36.], [109.5, 54.5, 35.], [107.5, 51.5, 35.], [107., 51.5, 35.], [106.5, 53.5, 35.], [107., 52.5, 35.], [108.5, 53., 35.]],
    [[69.5, 4., 2.], [68.5, 4.5, 0.], [71., 4., 0.], [121.5, 53.5, 73.], [123.5, 104., 79.], [106.5, 15.5, 25.], [106., 15.5, 25.], [77., 6., 27.]],
    [[78., 5.5, 25.], [79., 8.5, 25.], [77.5, 6., 25.], [75., 4.5, 25.], [74., 5., 25.], [72.5, 6.5, 25.], [74., 5., 25.], [77., 5., 25.]],
    [[46., 45., -29.], [105., 64., 31.], [106., 69., 0.], [65.5, 71., -27.], [86., 28., 43.], [56., 25., 0.], [56., 25., 0.], [56., 25., 0.]],
    [[69.3, 3.9, 2.], [68.6, 3.6, 2.], [67.4, 3.2, 0.], [65.8, 2.7, -1.], [64.0, 2.2, -3.], [61.8, 1.7, -5.], [59.4, 1.3, -6.], [56.6, 1.0, -9.]],
    [[53.8, 0.9, -11.], [50.8, 1.1, -13.], [47.8, 1.4, -16.], [44.7, 1.9, -18.], [41.8, 2.8, -21.], [38.9, 3.9, -23.], [36.2, 5.1, -26.], [33.7, 6.4, -28.]],
    [[31.5, 8.0, -29.], [29.6, 9.4, -32.], [27.9, 10.9, -34.], [26.5, 12.3, -35.], [25.4, 13.3, -37.], [24.7, 14.3, -37.], [24.2, 14.8, -38.], [24.0, 15.0, -38.]],
    [[33.9, 7.1, -30.], [52.4, -1.0, -18.], [76.7, -1.8, -1.], [95.9, 6.0, 14.], [104.0, 12.6, 22.], [106.5, 15.5, 24.], [105.8, 15.0, 25.], [104.0, 13.8, 23.]],
    [[101.1, 12.0, 21.], [97.2, 10.1, 18.], [92.6, 8.2, 15.], [87.5, 6.5, 12.], [82.3, 5.3, 9.], [77.3, 4.5, 6.], [73.3, 4.2, 4.], [70.5, 4.0, 3.]],
];
/// The cells where she lays her head on her back. Everything on it faces the other way there.
const LAID_BACK: [(u32, u32); 2] = [(4, 0), (4, 3)];
/// The top of her head while she walks towards you, in the first four, or away from you.
#[rustfmt::skip]
const TURNED: [[f64; 3]; 8] = [[53.5, 12.5, 22.], [53.5, 8.5, 21.], [54., 11., 21.], [54.5, 9.5, 21.], [54., 11.5, 22.], [53., 10., 22.], [52.5, 9.5, 21.], [53.5, 13., 21.]];
const FRONT: [f64; 3] = [68., 2.5, 21.];
const KNOCKING: [f64; 3] = [65., 62., 21.];

fn ghost_head(pose: &str) -> [f64; 3] {
    match pose {
        "back" => [35.5, 19.5, 25.],
        "blink" => [41.5, 17.5, 35.],
        "wave" => [40.5, 17.5, 35.],
        "boo" => [43., 17., 40.],
        "giggle" => [41., 19., 36.],
        "fly1" => [60.5, 19., 16.],
        "fly2" => [60.5, 19.5, 13.],
        "angry" => [50., 18.5, 15.],
        "carry" => [25., 22., -9.],
        "held1" => [41., 18.5, 35.],
        "held2" => [41.5, 18.5, 35.],
        "knock1" => [29.5, 22.5, 35.],
        "knock2" => [31.5, 22.5, 35.],
        "front" => [42., 17., 35.],
        "side" => [40., 17., 35.],
        "rear" => [36.5, 19., 25.],
        _ => [40.5, 17.5, 35.],
    }
}

/// Every hat as it is drawn: its size, the part of it that marks the crown of the head, and its own tilt.
#[rustfmt::skip]
const HATS: [(&str, [f64; 2], [f64; 2], f64); 37] = [
    ("booh-back-pickelhaube", [46.2, 62.5], [0.387, 0.437], -25.),
    ("booh-back-pumpkin", [54.0, 47.3], [0.407, 0.656], -25.),
    ("booh-back-santa", [62.9, 40.3], [0.554, 0.473], -25.),
    ("booh-crown", [43.9, 26.3], [0.472, 0.453], -35.),
    ("booh-fly-pickelhaube", [58.6, 59.3], [0.467, 0.651], -16.),
    ("booh-fly-pumpkin", [52.6, 43.3], [0.470, 0.603], -16.),
    ("booh-fly-santa", [77.7, 40.4], [0.641, 0.493], -16.),
    ("booh-party", [18.2, 24.5], [0.352, 0.771], -35.),
    ("booh-pickelhaube", [51.8, 58.5], [0.513, 0.595], -35.),
    ("booh-pumpkin", [52.3, 41.6], [0.492, 0.378], -35.),
    ("booh-santa", [64.9, 45.6], [0.367, 0.363], -35.),
    ("booh-tophat", [28.5, 21.1], [0.456, 0.671], -35.),
    ("goose-back-crown", [26.3, 18.1], [0.344, 0.282], -22.),
    ("goose-back-party", [18.6, 25.4], [0.276, 0.721], -22.),
    ("goose-back-pickelhaube", [27.4, 34.6], [0.348, 0.340], -22.),
    ("goose-back-pumpkin", [48.0, 50.3], [0.416, 0.229], -22.),
    ("goose-back-santa", [46.0, 29.4], [0.554, 0.473], -25.),
    ("goose-back-tophat", [25.8, 19.9], [0.341, 0.491], -22.),
    ("goose-crown", [31.6, 21.0], [0.451, 0.560], -1.),
    ("goose-front-crown", [28.6, 17.8], [0.358, 0.518], -21.),
    ("goose-front-party", [17.1, 19.8], [0.266, 0.795], -21.),
    ("goose-front-pickelhaube", [29.6, 29.1], [0.365, 0.521], -21.),
    ("goose-front-pumpkin", [47.1, 50.8], [0.415, 0.236], -21.),
    ("goose-front-santa", [46.0, 32.3], [0.367, 0.400], -35.),
    ("goose-front-tophat", [22.2, 14.6], [0.319, 0.723], -21.),
    ("goose-knock-crown", [40.9, 30.8], [0.401, 0.279], -21.),
    ("goose-knock-party", [32.4, 48.8], [0.374, 0.537], -21.),
    ("goose-knock-pickelhaube", [36.6, 45.6], [0.393, 0.549], -21.),
    ("goose-knock-pumpkin", [66.8, 95.2], [0.439, 0.293], -21.),
    ("goose-knock-santa", [61.0, 42.9], [0.350, 0.735], -35.),
    ("goose-knock-tophat", [43.1, 34.3], [0.409, 0.212], -21.),
    ("goose-party", [21.0, 25.3], [0.625, 0.658], -1.),
    ("goose-pickelhaube", [42.2, 38.5], [0.383, 0.431], -1.),
    ("goose-police", [46.0, 26.6], [0.360, 0.640], -26.),
    ("goose-pumpkin", [51.7, 52.7], [0.428, 0.235], -1.),
    ("goose-santa", [53.0, 27.5], [0.640, 0.530], -4.),
    ("goose-tophat", [35.5, 23.9], [0.399, 0.499], -1.),
];
/// Where the crown is in the front views once she stands still.
const STANDING: [(&str, [f64; 2]); 6] = [
    ("crown", [0.464, 0.153]),
    ("party", [0.442, 0.466]),
    ("pickelhaube", [0.467, 0.299]),
    ("pumpkin", [0.479, 0.108]),
    ("santa", [0.420, 0.340]),
    ("tophat", [0.455, 0.280]),
];

type Fit = (&'static str, [f64; 4]);

/// Which picture he wears from the side, from ahead and from behind, and where on his head: the
/// place, the tilt in degrees and how much larger than on her.
const ON_RACCOON: [(&str, [Fit; 3]); 6] = [
    (
        "crown",
        [
            ("goose-crown", [24.5, 10., 2., 1.12]),
            ("goose-front-crown", [28.5, 2.5, 21., 1.25]),
            ("goose-back-crown", [26.5, 6., 22., 1.25]),
        ],
    ),
    (
        "party",
        [("goose-party", [26., 10., 8., 1.25]), ("goose-front-party", [28.5, 1.5, 21., 1.35]), ("goose-back-party", [26., 4., 22., 1.35])],
    ),
    (
        "pickelhaube",
        [
            ("goose-pickelhaube", [24., 11., -3., 1.12]),
            ("goose-front-pickelhaube", [28.5, 3., 21., 1.25]),
            ("goose-back-pickelhaube", [25.5, 6., 22., 1.25]),
        ],
    ),
    (
        "pumpkin",
        [("booh-fly-pumpkin", [23., 9.5, 16., 0.92]), ("booh-pumpkin", [28.5, 5., 35., 1.]), ("booh-back-pumpkin", [28.5, 8., 25., 1.])],
    ),
    (
        "santa",
        [("goose-santa", [25., 11., 2., 1.]), ("goose-front-santa", [28., 5., 28., 1.]), ("goose-back-santa", [28.5, 9., 28., 1.05])],
    ),
    (
        "tophat",
        [("goose-tophat", [25., 10., 2., 1.15]), ("goose-front-tophat", [28.5, 3., 21., 1.5]), ("goose-back-tophat", [25.5, 6., 22., 1.5])],
    ),
];

// These look different from ahead and from behind.
const SIDED: [&str; 3] = ["santa", "pumpkin", "pickelhaube"];

pub(crate) const HELMET: &str = "pickelhaube";

/// The hat of the day, or the one she was given.
fn hat(w: &World) -> &str {
    let m = &w.moment;
    if w.settings.special_days {
        match (m.month, m.day) {
            (12, 24..=26) => return "santa",
            (10, 31) => return "pumpkin",
            _ if m.weekday == 5 && m.minute >= 14 * 60 => return "party",
            _ => {}
        }
    }
    let who = w.who.unwrap_or(Helper::Goose);
    w.settings.hats.get(who.id()).map_or("none", String::as_str)
}

fn worn(w: &World) -> Option<&str> {
    let hat = if w.g.helmet {
        HELMET
    } else if w.g.armoured {
        "none"
    } else {
        hat(w)
    };
    (hat != "none").then_some(hat)
}

/// Whether a hat hides the halo.
pub(crate) fn cut(w: &World, who: Helper) -> bool {
    who == Helper::Booh && worn(w).is_some()
}

fn put_on(file: &str, [x, y, tilt]: [f64; 3], standing: bool, mirrored: bool, red: f64, c: &mut dyn Canvas) {
    let Some((_, [width, height], mut crown, own)) = HATS.iter().find(|h| h.0 == file).copied() else { return };
    if let Some((_, at)) = STANDING.iter().find(|s| standing && file.ends_with(s.0)) {
        crown = *at;
    }
    let pivot = Vec2::new(width * crown[0], height * crown[1]);
    let side = if mirrored { Affine::FLIP_X } else { Affine::IDENTITY };
    let turn = Affine::rotate(tilt.to_radians()) * side * Affine::rotate(own.to_radians());
    c.begin(Group::Move(Affine::translate(Point::new(x, y).to_vec2()) * turn * Affine::translate(-pivot)));
    let picture = Picture::Ours(format!("props/hats/{file}").into());
    crate::figure::reddened(red, c, |tint, c| c.picture(&picture, crate::figure::WHOLE, Rect::new(0., 0., width, height), tint));
    c.end();
}

pub(crate) fn on_her(w: &World, c: &mut dyn Canvas) {
    let Some(hat) = worn(w) else { return };
    let g = &w.g;
    let knocking = g.front && w.now < g.leaning_in;
    let (view, head) = match g.turn {
        _ if knocking => ("knock-", KNOCKING),
        _ if g.front => ("front-", FRONT),
        Some(turn) => (if turn < 4 { "front-" } else { "back-" }, TURNED[turn as usize]),
        None => ("", HEADS[g.row as usize][g.col as usize]),
    };
    let mirrored = view.is_empty() && LAID_BACK.contains(&(g.row, g.col));
    put_on(&format!("goose-{view}{hat}"), head, g.front && !knocking, mirrored, g.furious, c);
}

/// A hat for somebody who only looks like her.
pub(crate) fn on_double(hat: &str, col: u32, row: u32, c: &mut dyn Canvas) {
    put_on(hat, HEADS[row as usize][col as usize], false, false, 0., c);
}

pub(crate) fn on_him(w: &World, c: &mut dyn Canvas) {
    let Some(hat) = worn(w) else { return };
    let pose = w.g.pose.now;
    let view = match pose {
        _ if !SIDED.contains(&hat) => "",
        "back" | "rear" => "back-",
        "fly1" | "fly2" | "angry" | "carry" => "fly-",
        _ => "",
    };
    put_on(&format!("booh-{view}{hat}"), ghost_head(pose), false, false, 0., c);
}

/// Draws on the picture of his head.
pub(crate) fn on_raccoon(w: &World, stance: Stance, c: &mut dyn Canvas) {
    let sideways = matches!(stance, Stance::Fours | Stance::Upright);
    if let Some(name) = w.errand.as_ref().and_then(|e| e.topped) {
        return loot::on_his_head(name, sideways, c);
    }
    let Some(hat) = worn(w) else { return };
    let ahead = !sideways && stance != Stance::Away;
    let view = match stance {
        _ if sideways => 0,
        Stance::Away => 2,
        _ => 1,
    };
    let Some((_, views)) = ON_RACCOON.iter().find(|(name, _)| *name == hat) else { return };
    let (file, [x, y, tilt, size]) = views[view];
    c.begin(Group::Move(Affine::translate((x, y)) * Affine::scale(size)));
    put_on(file, [0., 0., tilt], ahead && file.starts_with("goose"), false, 0., c);
    c.end();
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::goose::tests::{Paper, goose};

    #[test]
    fn a_hat_turns_with_the_head_she_lays_on_her_back() {
        let goose = goose(json!({ "hats": { "goose": "santa" } }));
        for (row, col, mirrored) in [(0, 0, 0), (4, 0, 1), (4, 1, 0), (4, 3, 1)] {
            let mut paper = Paper::default();
            goose.play.with(|w| {
                (w.g.row, w.g.col) = (row, col);
                on_her(w, &mut paper);
            });
            assert_eq!((paper.strokes, paper.mirrored), (1, mirrored), "row {row}, column {col}");
        }
    }
}
