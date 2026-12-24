//! The noises that come from no file: a chick, a kick, a splash, and the honk after a deep breath.

use std::f64::consts::TAU;

use super::clip::{Clip, Frame};

/// How long the breath lasts.
const BREATH: f64 = 2.;

/// Points of seconds and levels with straight lines between them, up from silence.
type Course<'a> = &'a [(f64, f64)];

fn level(course: Course, t: f64) -> f64 {
    let (mut from, mut was) = (0., 0.);
    for &(to, level) in course {
        if t < to {
            return was + (level - was) * (t - from) / (to - from);
        }
        (from, was) = (to, level);
    }
    was
}

/// A pitch glides evenly to the ear, which hears in ratios.
fn pitch(course: Course, t: f64) -> f64 {
    let (mut from, mut was) = course[0];
    for &(to, hz) in &course[1..] {
        if t < to {
            return was * (hz / was).powf((t - from) / (to - from));
        }
        (from, was) = (to, hz);
    }
    was
}

/// A filter with two poles, as the web describes it.
struct Filter {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Filter {
    fn low(rate: f64, hz: f64, q: f64) -> Self {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let alpha = sin / (2. * 10f64.powf(q / 20.));
        let b = (1. - cos) / 2.;
        Self::new([b, 2. * b, b], cos, alpha)
    }

    fn band(rate: f64, hz: f64, q: f64) -> Self {
        let (sin, cos) = (TAU * hz / rate).sin_cos();
        let alpha = sin / (2. * q);
        Self::new([alpha, 0., -alpha], cos, alpha)
    }

    fn new(b: [f64; 3], cos: f64, alpha: f64) -> Self {
        let a0 = 1. + alpha;
        Self { b: b.map(|b| b / a0), a: [-2. * cos / a0, (1. - alpha) / a0], x: [0.; 2], y: [0.; 2] }
    }

    fn pass(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.b[1] * self.x[0] + self.b[2] * self.x[1] - self.a[0] * self.y[0] - self.a[1] * self.y[1];
        self.x = [x, self.x[0]];
        self.y = [y, self.y[0]];
        y
    }
}

struct Sheet {
    rate: f64,
    sound: Vec<f64>,
}

impl Sheet {
    fn new(rate: f64, seconds: f64) -> Self {
        Self { rate, sound: vec![0.; (rate * seconds) as usize] }
    }

    fn add(&mut self, from: f64, seconds: f64, mut sound: impl FnMut(f64) -> f64) {
        let start = (from * self.rate) as usize;
        for (i, into) in self.sound.iter_mut().skip(start).take((seconds * self.rate) as usize).enumerate() {
            *into += sound(i as f64 / self.rate);
        }
    }

    fn tone(&mut self, from: f64, seconds: f64, pitches: Course, levels: Course) {
        let (rate, mut turn) = (self.rate, 0.);
        self.add(from, seconds, |t| {
            let sound = (turn * TAU).sin() * level(levels, t);
            turn += pitch(pitches, t) / rate;
            sound
        });
    }

    fn hiss(&mut self, seconds: f64, mut filter: Filter, levels: Course) {
        self.add(0., seconds, |t| filter.pass(fastrand::f64() * 2. - 1.) * level(levels, t));
    }

    fn clip(self) -> Clip {
        Clip { rate: self.rate, frames: self.sound.into_iter().map(|x| [x as f32; 2]).collect() }
    }
}

pub fn peep(rate: f64) -> Clip {
    let p = 0.9 + fastrand::f64() * 0.25;
    let mut sheet = Sheet::new(rate, 0.25);
    let times: &[f64] = if fastrand::bool() { &[0.] } else { &[0., 0.13] };
    for &at in times {
        sheet.tone(at, 0.11, &[(0., 3600. * p), (0.04, 4100. * p), (0.1, 2500. * p)], &[(0.008, 0.35), (0.07, 0.2), (0.1, 0.)]);
    }
    sheet.clip()
}

/// A soft kick against a ball or an egg.
pub fn thump(rate: f64, loud: f64) -> Clip {
    let mut sheet = Sheet::new(rate, 0.18);
    sheet.tone(0., 0.17, &[(0., 190.), (0.15, 65.)], &[(0.005, 0.9 * loud), (0.16, 0.)]);
    sheet.hiss(0.03, Filter::low(rate, 900., 0.7), &[(0.002, 0.3 * loud), (0.03, 0.)]);
    sheet.clip()
}

pub fn splash(rate: f64) -> Clip {
    let mut sheet = Sheet::new(rate, 0.62);
    sheet.hiss(0.6, Filter::band(rate, 1300., 0.6), &[(0.01, 0.8), (0.12, 0.45), (0.6, 0.)]);
    for at in [0.05, 0.14, 0.22] {
        let (from, to) = (600. + fastrand::f64() * 500., 1500. + fastrand::f64() * 600.);
        sheet.tone(at, 0.08, &[(0., from), (0.07, to)], &[(0.004, 0.25), (0.07, 0.)]);
    }
    sheet.clip()
}

/// A honk and her voice held behind it like a horn blast for as long as the breath lasts, with an octave
/// lower underneath, driven so hard that it is the loudest thing she ever says.
pub fn bellow(rate: f64, honk: &Clip) -> Clip {
    let mut frames = vec![[0f32; 2]; (BREATH * rate) as usize];
    for (speed, loud) in [(1., 1.4), (0.5, 0.9)] {
        hold(honk, rate, speed, loud, &mut frames);
    }
    let breath = [(0.03, 1.), (BREATH - 0.35, 0.85), (BREATH, 0.)];
    for (i, frame) in frames.iter_mut().enumerate() {
        let t = i as f64 / rate;
        let level = level(&breath, t) as f32;
        let [left, right] = honk.at(t * honk.rate).map(|x| x * 1.2);
        let [blast_left, blast_right] = frame.map(|x| (3. * (x * level).clamp(-1., 1.)).tanh());
        *frame = [left + blast_left, right + blast_right];
    }
    Clip { rate, frames }
}

/// The middle of the honk, where the pitch holds, laid down again and again in overlapping slices, so it
/// carries on without a click until she runs out of air.
fn hold(honk: &Clip, rate: f64, speed: f64, loud: f64, into: &mut [Frame]) {
    let slice = honk.seconds() * 0.4 / speed;
    let length = (slice * rate) as usize;
    for start in (0..into.len()).step_by(length / 2) {
        let from = honk.seconds() * (0.28 + fastrand::f64() * 0.04);
        for (i, frame) in into[start..].iter_mut().take(length).enumerate() {
            let t = i as f64 / rate;
            let level = level(&[(slice / 2., loud), (slice, 0.)], t) as f32;
            let [left, right] = honk.at((from + t * speed) * honk.rate);
            *frame = [frame[0] + left * level, frame[1] + right * level];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(frames: &[Frame]) -> f32 {
        frames.iter().map(|f| f[0].abs()).fold(0., f32::max)
    }

    /// Counts how often a sound passes through zero in a second.
    fn crossings(clip: &Clip, from: f64, to: f64) -> f64 {
        let part = &clip.frames[(from * clip.rate) as usize..(to * clip.rate) as usize];
        part.windows(2).filter(|two| (two[0][0] < 0.) != (two[1][0] < 0.)).count() as f64 / (to - from)
    }

    #[test]
    fn a_thump_falls_deep_and_dies_away() {
        let clip = thump(48_000., 1.);
        assert!(crossings(&clip, 0.04, 0.08) > crossings(&clip, 0.1, 0.15));
        assert!((0.5..1.2).contains(&loudest(&clip.frames)));
        assert!(loudest(&clip.frames[7900..]) < 0.01);
        assert!(loudest(&thump(48_000., 0.5).frames) < 0.7);
    }

    #[test]
    fn a_peep_is_high_and_short() {
        let clip = peep(48_000.);
        let twice = crossings(&clip, 0.01, 0.05);
        assert!((6000. ..10_000.).contains(&twice), "{twice}");
        assert!(loudest(&clip.frames) < 0.36);
    }

    #[test]
    fn a_bellow_holds_until_the_breath_is_out() {
        let tone = (0..24_000).map(|i| [(f64::from(i) * 0.05).sin() as f32 * 0.6; 2]).collect();
        let clip = bellow(48_000., &Clip { rate: 48_000., frames: tone });
        for second in [0.2, 0.7, 1.2, 1.6] {
            let from = (second * 48_000.) as usize;
            assert!(loudest(&clip.frames[from..from + 2400]) > 0.7, "at {second} s");
        }
        assert!(loudest(&clip.frames[95_500..]) < 0.1);
    }

    #[test]
    fn a_splash_is_loudest_when_it_lands() {
        let clip = splash(48_000.);
        assert!(loudest(&clip.frames[..4800]) > loudest(&clip.frames[24_000..]));
    }
}
