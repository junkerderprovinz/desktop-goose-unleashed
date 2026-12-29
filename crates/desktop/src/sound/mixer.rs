use std::collections::HashMap;
use std::sync::Arc;

use super::clip::{Clip, Frame};
use super::squash::Squash;

/// An mp3 starts and ends with a little padding, which would click on every turn of a loop.
const PADDING: f64 = 0.03;
const BAND: f64 = 0.8;
const HUSH: f64 = 0.05;

/// A level on its way to another one, faster at first and slower towards the end.
struct Level {
    now: f64,
    to: f64,
    rate: f64,
}

impl Level {
    fn at(level: f64) -> Self {
        Self { now: level, to: level, rate: 1. }
    }

    fn head(&mut self, to: f64, ease: f64, rate: f64) {
        self.to = to;
        self.rate = 1. - (-1. / (ease * rate)).exp();
    }

    fn next(&mut self) -> f32 {
        self.now += (self.to - self.now) * self.rate;
        self.now as f32
    }
}

struct Voice {
    clip: Arc<Clip>,
    /// In frames of the clip.
    at: f64,
    pace: f64,
    level: Level,
    turns: bool,
    /// Frames until it is cut off.
    left: Option<u64>,
}

impl Voice {
    fn new(clip: Arc<Clip>, level: f64, pitch: f64, from: f64, rate: f64) -> Self {
        let pace = clip.rate / rate * pitch;
        Self { at: from * clip.rate, clip, pace, level: Level::at(level), turns: false, left: None }
    }

    fn next(&mut self) -> Frame {
        let level = self.level.next();
        let sound = self.clip.at(self.at);
        self.at += self.pace;
        if self.turns {
            let end = self.clip.frames.len() as f64 - PADDING * self.clip.rate;
            if self.at >= end {
                self.at -= end - PADDING * self.clip.rate;
            }
        }
        if let Some(left) = &mut self.left {
            *left = left.saturating_sub(1);
        }
        sound.map(|x| x * level)
    }

    fn fade(&mut self, ease: f64, rate: f64) {
        self.level.head(0., ease, rate);
        self.left = Some((ease * 5. * rate) as u64);
    }

    fn is_over(&self) -> bool {
        self.left == Some(0) || self.at >= self.clip.frames.len() as f64 || (self.turns && self.level.to == 0. && self.level.now < 0.0001)
    }
}

/// Mixes everything that sounds at the moment into one stream.
pub struct Mixer {
    rate: f64,
    volume: f64,
    voices: Vec<Voice>,
    loops: HashMap<&'static str, Voice>,
    band: Option<Voice>,
    squash: Squash,
}

impl Mixer {
    pub fn new(rate: f64, volume: f64) -> Self {
        Self { rate, volume, voices: vec![], loops: HashMap::new(), band: None, squash: Squash::new(rate) }
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn volume(&mut self, volume: f64) {
        self.volume = volume;
        if volume == 0. {
            self.voices.clear();
        }
    }

    /// Fades out every single sound, but neither the loops nor the band.
    pub fn hush(&mut self) {
        for voice in &mut self.voices {
            voice.fade(HUSH, self.rate);
        }
    }

    pub fn play(&mut self, clip: Arc<Clip>, level: f64, pitch: f64) {
        self.voices.push(Voice::new(clip, level, pitch, 0., self.rate));
    }

    /// Turns a loop up or down, and starts it if it is not running yet.
    pub fn keep(&mut self, name: &'static str, clip: Arc<Clip>, level: f64, ease: f64) {
        let rate = self.rate;
        let voice = self.loops.entry(name).or_insert_with(|| Voice { turns: true, ..Voice::new(clip, 0., 1., PADDING, rate) });
        voice.level.head(level, ease, rate);
    }

    pub fn strike_up(&mut self, tune: Arc<Clip>, from: f64) {
        self.band = Some(Voice::new(tune, BAND, 1., from, self.rate));
    }

    pub fn silence(&mut self, ease: f64) {
        if let Some(mut band) = self.band.take() {
            band.fade(ease, self.rate);
            self.voices.push(band);
        }
    }

    /// How many seconds into the tune the band is.
    pub fn band(&self) -> Option<f64> {
        self.band.as_ref().map(|band| band.at / band.clip.rate)
    }

    pub fn is_idle(&self) -> bool {
        self.voices.is_empty() && self.loops.is_empty() && self.band.is_none()
    }

    pub fn next(&mut self) -> Frame {
        let voices = self.voices.iter_mut().chain(self.loops.values_mut()).chain(&mut self.band);
        let mix = voices.map(Voice::next).fold([0.; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
        self.voices.retain(|voice| !voice.is_over());
        self.loops.retain(|_, voice| !voice.is_over());
        self.band.take_if(|band| band.is_over());
        self.squash.pass(mix).map(|x| x * self.volume as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.;

    fn hum(seconds: f64) -> Arc<Clip> {
        let frames = (0..(seconds * RATE) as usize).map(|i| [(i as f32 * 0.05).sin() * 0.3; 2]).collect();
        Arc::new(Clip { rate: RATE, frames })
    }

    fn run(mixer: &mut Mixer, seconds: f64) -> f32 {
        (0..(seconds * RATE) as usize).map(|_| mixer.next()[0].abs()).fold(0., f32::max)
    }

    #[test]
    fn a_clip_plays_once_and_faster_when_it_is_higher() {
        let mut mixer = Mixer::new(RATE, 0.5);
        mixer.play(hum(0.4), 1., 2.);
        assert!(run(&mut mixer, 0.19) > 0.1);
        assert!(!mixer.is_idle());
        run(&mut mixer, 0.02);
        assert!(mixer.is_idle());
    }

    #[test]
    fn a_loop_goes_on_until_it_is_turned_down() {
        let mut mixer = Mixer::new(RATE, 0.5);
        mixer.keep("wind", hum(0.3), 0.6, 0.08);
        run(&mut mixer, 1.);
        assert!(run(&mut mixer, 1.) > 0.1);
        mixer.keep("wind", hum(0.3), 0., 0.08);
        run(&mut mixer, 1.);
        assert!(mixer.is_idle());
    }

    #[test]
    fn what_is_dragged_along_turns_without_a_click() {
        let files = crate::files::on_disk();
        for name in ["drag-bin", "drag-safe", "drag-window", "drag-paper", "brushes"] {
            let clip = Clip::read(files(&format!("sounds/{name}.mp3")).unwrap()).unwrap();
            let start = (PADDING * clip.rate) as usize;
            let end = clip.frames.len() - start;
            let power = |from: usize, minus: Option<usize>| -> f32 {
                (0..1000).map(|i| (clip.frames[from + i][0] - minus.map_or(0., |m| clip.frames[m + i][0])).powi(2)).sum()
            };
            assert!(power(end, Some(start)) < 0.05 * power(start, None), "{name}");
        }
    }

    #[test]
    fn the_band_says_how_far_it_is_and_fades_out() {
        let mut mixer = Mixer::new(RATE, 0.5);
        mixer.strike_up(hum(5.), 1.5);
        run(&mut mixer, 1.);
        assert!((mixer.band().unwrap() - 2.5).abs() < 0.001);
        mixer.silence(0.1);
        assert_eq!(mixer.band(), None);
        assert!(!mixer.is_idle());
        run(&mut mixer, 0.6);
        assert!(mixer.is_idle());
    }

    #[test]
    fn a_long_sound_does_not_come_back_after_the_volume_was_down() {
        let mut mixer = Mixer::new(RATE, 0.5);
        mixer.play(hum(5.), 1., 1.);
        mixer.volume(0.);
        mixer.volume(0.5);
        assert!(mixer.is_idle());
    }

    #[test]
    fn a_hush_ends_the_single_sounds_and_leaves_the_band_playing() {
        let mut mixer = Mixer::new(RATE, 0.5);
        mixer.strike_up(hum(5.), 0.);
        mixer.play(hum(5.), 1., 1.);
        mixer.hush();
        run(&mut mixer, 0.5);
        assert!(mixer.voices.is_empty() && mixer.band().is_some());
    }

    #[test]
    fn nothing_is_heard_at_volume_zero() {
        let mut mixer = Mixer::new(RATE, 0.);
        mixer.play(hum(0.2), 1., 1.);
        assert_eq!(run(&mut mixer, 0.2), 0.);
    }
}
