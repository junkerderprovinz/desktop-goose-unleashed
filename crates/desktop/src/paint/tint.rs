//! The colour filters of the style sheet, for pixels that are not multiplied with their alpha yet.

use goose_core::Tint;

type Matrix = [[f32; 3]; 3];

enum Step {
    Brightness(f32),
    Contrast(f32),
    Mix(Matrix),
}

use Step::{Brightness, Contrast, Mix};

const RED: [u8; 3] = [0xd4, 0x14, 0x0a];
const SEPIA: Matrix = [[0.393, 0.769, 0.189], [0.349, 0.686, 0.168], [0.272, 0.534, 0.131]];
/// How much each colour adds to what the eye takes for brightness.
const LUMA: [f32; 3] = [0.213, 0.715, 0.072];

fn saturate(s: f32) -> Matrix {
    [0, 1, 2].map(|row| [0, 1, 2].map(|col| LUMA[col] * (1. - s) + if row == col { s } else { 0. }))
}

fn turn_hue(degrees: f32) -> Matrix {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let around = [[-0.213, -0.715, 0.928], [0.143, 0.140, -0.283], [-0.787, 0.715, 0.072]];
    let grey = saturate(cos);
    [0, 1, 2].map(|row| [0, 1, 2].map(|col| grey[row][col] + around[row][col] * sin))
}

pub fn apply(tint: Tint, pixels: &mut [[u8; 4]]) {
    let steps = match tint {
        Tint::None => return,
        Tint::Shaded => vec![Brightness(0.8)],
        Tint::Muddy => vec![Brightness(0.42), Mix(saturate(0.6))],
        Tint::Furious => vec![Brightness(0.6), Mix(SEPIA), Mix(saturate(15.)), Mix(turn_hue(-43.)), Contrast(1.15)],
        Tint::Black => vec![Brightness(0.04)],
        Tint::Red => return pixels.iter_mut().for_each(|pixel| pixel[..3].copy_from_slice(&RED)),
    };
    for pixel in pixels.iter_mut().filter(|pixel| pixel[3] > 0) {
        let mut color = [pixel[0], pixel[1], pixel[2]].map(|c| f32::from(c) / 255.);
        for step in &steps {
            color = match step {
                Brightness(k) => color.map(|c| c * k),
                Contrast(k) => color.map(|c| (c - 0.5) * k + 0.5),
                Mix(m) => m.map(|row| row[0] * color[0] + row[1] * color[1] + row[2] * color[2]),
            }
            .map(|c| c.clamp(0., 1.));
        }
        for (into, c) in pixel.iter_mut().zip(color) {
            *into = (c * 255.).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tinted(tint: Tint, color: [u8; 4]) -> [u8; 4] {
        let mut pixels = [color];
        apply(tint, &mut pixels);
        pixels[0]
    }

    #[test]
    fn mud_is_darker_and_duller() {
        let [r, g, b, a] = tinted(Tint::Muddy, [240, 150, 40, 200]);
        assert!(r < 110 && r > g && g > b);
        assert_eq!(a, 200);
        assert_eq!(tinted(Tint::Muddy, [100, 100, 100, 255]), [42, 42, 42, 255]);
    }

    #[test]
    fn white_feathers_turn_red_with_fury() {
        let [r, g, b, _] = tinted(Tint::Furious, [250, 250, 250, 255]);
        assert!(r == 255 && g < 130 && b < 130, "{r} {g} {b}");
    }

    #[test]
    fn a_silhouette_is_almost_black() {
        assert_eq!(tinted(Tint::Black, [255, 255, 255, 255]), [10, 10, 10, 255]);
    }

    #[test]
    fn a_glow_has_one_colour_and_keeps_the_shape() {
        assert_eq!(tinted(Tint::Red, [250, 180, 20, 90]), [212, 20, 10, 90]);
    }
}
