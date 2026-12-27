//! Recolours pictures the way the CSS filters do. Safari has none for a canvas.

use goose_core::Tint;

/// One filter: every channel becomes a mix of all three plus a constant, and stays between 0 and 1.
struct Filter {
    mix: [[f32; 3]; 3],
    plus: [f32; 3],
}

fn brightness(by: f32) -> Filter {
    Filter { mix: [[by, 0., 0.], [0., by, 0.], [0., 0., by]], plus: [0.; 3] }
}

fn contrast(by: f32) -> Filter {
    Filter { plus: [(1. - by) / 2.; 3], ..brightness(by) }
}

fn saturate(by: f32) -> Filter {
    let [r, g, b] = [0.213 * (1. - by), 0.715 * (1. - by), 0.072 * (1. - by)];
    Filter { mix: [[r + by, g, b], [r, g + by, b], [r, g, b + by]], plus: [0.; 3] }
}

fn sepia() -> Filter {
    Filter { mix: [[0.393, 0.769, 0.189], [0.349, 0.686, 0.168], [0.272, 0.534, 0.131]], plus: [0.; 3] }
}

fn hue_rotate(degrees: f32) -> Filter {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let mix = [
        [0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928],
        [0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283],
        [0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072],
    ];
    Filter { mix, plus: [0.; 3] }
}

fn solid(color: [u8; 3]) -> Filter {
    Filter { mix: [[0.; 3]; 3], plus: color.map(|c| f32::from(c) / 255.) }
}

fn filters(tint: Tint) -> Vec<Filter> {
    match tint {
        Tint::None => vec![],
        Tint::Shaded => vec![brightness(0.8)],
        Tint::Muddy => vec![brightness(0.42), saturate(0.6)],
        Tint::Furious => vec![brightness(0.6), sepia(), saturate(15.), hue_rotate(-43.), contrast(1.15)],
        Tint::Black => vec![brightness(0.04)],
        Tint::Red => vec![solid([0xd4, 0x14, 0x0a])],
    }
}

/// Recolours pixels of four bytes, red first and opacity last.
pub fn recolour(pixels: &mut [u8], tint: Tint) {
    let filters = filters(tint);
    for pixel in pixels.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] > 0) {
        let mut rgb = [pixel[0], pixel[1], pixel[2]].map(|c| f32::from(c) / 255.);
        for Filter { mix, plus } in &filters {
            let from = rgb;
            for ((c, m), plus) in rgb.iter_mut().zip(mix).zip(plus) {
                *c = (m[0] * from[0] + m[1] * from[1] + m[2] * from[2] + plus).clamp(0., 1.);
            }
        }
        for (byte, c) in pixel.iter_mut().zip(rgb) {
            *byte = (c * 255.).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tinted(rgba: [u8; 4], tint: Tint) -> [u8; 4] {
        let mut pixel = rgba;
        recolour(&mut pixel, tint);
        pixel
    }

    #[test]
    fn a_white_feather_takes_the_colour_of_her_mood() {
        assert_eq!(tinted([255, 255, 255, 255], Tint::None), [255, 255, 255, 255]);
        assert_eq!(tinted([255, 255, 255, 255], Tint::Muddy), [107, 107, 107, 255]);
        assert_eq!(tinted([255, 255, 255, 200], Tint::Black), [10, 10, 10, 200]);
        assert_eq!(tinted([255, 255, 255, 255], Tint::Furious), [255, 119, 102, 255]);
    }

    #[test]
    fn red_leaves_nothing_but_the_shape() {
        assert_eq!(tinted([255, 255, 255, 255], Tint::Red), [0xd4, 0x14, 0x0a, 255]);
        assert_eq!(tinted([12, 140, 40, 90], Tint::Red), [0xd4, 0x14, 0x0a, 90]);
    }

    #[test]
    fn mud_takes_some_of_the_orange_out_of_her_feet() {
        let [r, g, b, _] = tinted([240, 140, 40, 255], Tint::Muddy);
        assert!(r > g && g > b && r < 110 && r - b < 60, "{r} {g} {b}");
    }
}
