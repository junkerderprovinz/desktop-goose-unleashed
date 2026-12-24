//! The dynamics compressor of a web view with its default settings, because every level was chosen by ear with it.
//! It follows the one in Chromium step by step.

use std::f32::consts::FRAC_PI_2;

use super::clip::Frame;

const THRESHOLD: f32 = -24.;
const KNEE: f32 = 30.;
const RATIO: f32 = 12.;
const ATTACK: f32 = 0.003;
const RELEASE: f32 = 0.25;
/// How far it hears ahead, in seconds.
const AHEAD: f32 = 0.006;
/// The gain gets a new course every so many frames.
const STRETCH: usize = 32;
/// The way back to full volume in frames is a polynomial of how far the gain is down.
const WAY_BACK: [[f32; 4]; 5] = [
    [1., 0., 0., 0.],
    [-1.578_832, 2.330_583_8, -0.914_119_4, 0.162_367_75],
    [0.533_414_3, -1.272_736_8, 0.925_885_6, -0.186_563_1],
    [0.087_834_63, -0.169_416_3, 0.085_880_58, -0.004_298_914],
    [-0.042_416_88, 0.111_569_38, -0.097_646_76, 0.028_494_263],
];
const ZONES: [f32; 4] = [0.09, 0.16, 0.42, 0.98];

fn db(level: f32) -> f32 {
    20. * level.log10()
}

fn level(db: f32) -> f32 {
    10f32.powf(0.05 * db)
}

/// What comes out for what goes in: the same up to the threshold, a bend, and then a slope.
struct Curve {
    bend: f32,
}

impl Curve {
    fn new() -> Self {
        let (mut low, mut high) = (0.1f32, 10_000f32);
        let mut bend = 5.;
        for _ in 0..15 {
            if Self::slope(level(THRESHOLD + KNEE), bend) < 1. / RATIO {
                high = bend;
            } else {
                low = bend;
            }
            bend = (low * high).sqrt();
        }
        Self { bend }
    }

    fn knee(x: f32, bend: f32) -> f32 {
        let start = level(THRESHOLD);
        if x < start { x } else { start + (1. - (-bend * (x - start)).exp()) / bend }
    }

    fn slope(x: f32, bend: f32) -> f32 {
        let next = x * 1.001;
        (db(Self::knee(next, bend)) - db(Self::knee(x, bend))) / (db(next) - db(x))
    }

    fn squash(&self, x: f32) -> f32 {
        let end = THRESHOLD + KNEE;
        if x < level(end) {
            return Self::knee(x, self.bend);
        }
        level(db(Self::knee(level(end), self.bend)) + (db(x) - end) / RATIO)
    }
}

pub struct Squash {
    rate: f32,
    curve: Curve,
    makeup: f32,
    heard: f32,
    gain: f32,
    /// How far the gain fell at most since it last rose.
    fall: Option<f32>,
    /// What each frame does to the gain until the end of the stretch.
    course: Course,
    left: usize,
    ahead: Vec<Frame>,
    at: usize,
}

#[derive(Clone, Copy)]
enum Course {
    Down { to: f32, rate: f32 },
    Up(f32),
}

impl Squash {
    pub fn new(rate: f64) -> Self {
        let rate = rate as f32;
        let curve = Curve::new();
        let makeup = (1. / curve.squash(1.)).powf(0.6);
        let ahead = vec![[0.; 2]; (rate * AHEAD) as usize];
        Self { rate, curve, makeup, heard: 0., gain: 1., fall: None, course: Course::Up(1.), left: 0, ahead, at: 0 }
    }

    pub fn pass(&mut self, frame: Frame) -> Frame {
        if self.left == 0 {
            self.left = STRETCH;
            self.course = self.plan();
        }
        self.left -= 1;
        self.listen(frame);
        self.gain = match self.course {
            Course::Down { to, rate } => self.gain + (to - self.gain) * rate,
            Course::Up(rate) => self.gain * rate,
        }
        .min(1.);

        let late = std::mem::replace(&mut self.ahead[self.at], frame);
        self.at = (self.at + 1) % self.ahead.len();
        let gain = self.makeup * (FRAC_PI_2 * self.gain).sin();
        late.map(|x| x * gain)
    }

    fn plan(&mut self) -> Course {
        let wanted = self.heard.asin() / FRAC_PI_2;
        let rises = wanted > self.gain;
        let apart = if wanted == 0. { if rises { -1. } else { 1. } } else { db(self.gain / wanted) };
        if rises {
            self.fall = None;
            let x = 0.25 * (apart.clamp(-12., 0.) + 12.);
            let part = |by: &[f32; 4]| by.iter().zip(ZONES).map(|(by, zone)| by * zone).sum::<f32>();
            let frames = RELEASE * self.rate * WAY_BACK.iter().rev().fold(0., |sum, by| sum * x + part(by));
            return Course::Up(level(5. / frames));
        }
        let fall = self.fall.map_or(apart, |fall| fall.max(apart));
        self.fall = Some(fall);
        let rate = 1. - (0.25 / fall.max(0.5)).powf(1. / (ATTACK * self.rate));
        Course::Down { to: wanted, rate }
    }

    /// Follows how much the loudest sound of late has to be turned down.
    fn listen(&mut self, frame: Frame) {
        let loud = frame[0].abs().max(frame[1].abs());
        let wanted = if loud <= 0.0001 { 1. } else { self.curve.squash(loud) / loud };
        let rate = if wanted > self.heard { level((-db(wanted)).max(2.) / (0.0025 * self.rate)) - 1. } else { 1. };
        self.heard = (self.heard + (wanted - self.heard) * rate).min(1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudness_of(input: f32) -> f32 {
        let mut squash = Squash::new(48_000.);
        (0..48_000).map(|i| squash.pass([input * (i as f32 * 0.06).sin(); 2])[0].abs()).skip(24_000).fold(0., f32::max)
    }

    #[test]
    fn quiet_sounds_come_up_and_loud_ones_stay_below_the_top() {
        let (quiet, loud) = (loudness_of(0.02), loudness_of(1.));
        assert!((0.03..0.08).contains(&quiet), "{quiet}");
        assert!((0.5..1.).contains(&loud), "{loud}");
        assert!(loudness_of(3.) < 1.3);
    }

    #[test]
    fn silence_stays_silent() {
        let mut squash = Squash::new(48_000.);
        assert!((0..5000).all(|_| squash.pass([0.; 2]) == [0.; 2]));
    }
}
