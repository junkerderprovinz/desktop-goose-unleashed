use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use goose_core::Cue;
use serde::Deserialize;

use super::clip::Clip;
use super::mixer::Mixer;
use super::noise;
use crate::files::Files;

/// A tune with the second each beat falls on.
#[derive(Deserialize)]
pub struct Tune {
    file: String,
    pub beats: Vec<f64>,
}

impl Tune {
    /// `sounds/own/` can name another recording.
    pub fn find(name: &str, files: &Files) -> Option<Self> {
        let score = files(&format!("sounds/own/{name}.json")).or_else(|| files(&format!("sounds/{name}.json")))?;
        serde_json::from_slice(&score).ok()
    }
}

pub struct Booth {
    files: Files,
    clips: HashMap<String, Option<Arc<Clip>>>,
    honks: Vec<Arc<Clip>>,
}

impl Booth {
    pub fn new(files: Files) -> Self {
        Self { files, clips: HashMap::new(), honks: vec![] }
    }

    /// The honks the user gave her take the place of the built-in ones.
    pub fn honks(&mut self, files: Vec<Vec<u8>>) {
        self.honks = files.into_iter().filter_map(Clip::read).map(Arc::new).collect();
    }

    pub fn play(&mut self, cue: Cue, mixer: &Mutex<Mixer>) {
        let rate = mixer.lock().unwrap().rate();
        // The device waits for the mixer, so reading a file has to be over before it is touched.
        let clip = match &cue {
            Cue::Volume(_) | Cue::Silence { .. } => None,
            Cue::Clip { name, .. } => self.clip(name),
            Cue::Loop { name, .. } => self.clip(name),
            Cue::Honk { .. } => self.honk(),
            Cue::Bellow => self.honk().map(|honk| Arc::new(noise::bellow(rate, &honk))),
            Cue::Peep => Some(Arc::new(noise::peep(rate))),
            Cue::Splash => Some(Arc::new(noise::splash(rate))),
            Cue::Thump { level } => Some(Arc::new(noise::thump(rate, *level))),
            Cue::Band { tune, .. } => Tune::find(tune, &self.files).and_then(|tune| self.file(&tune.file)),
        };
        let mut mixer = mixer.lock().unwrap();
        match (cue, clip) {
            (Cue::Volume(volume), _) => mixer.volume(volume),
            (Cue::Silence { ease }, _) => mixer.silence(ease),
            (_, None) => {}
            (Cue::Clip { level, .. }, Some(clip)) => mixer.play(clip, level, 1.),
            (Cue::Loop { name, level, ease }, Some(clip)) => mixer.keep(name, clip, level, ease),
            (Cue::Honk { pitch }, Some(clip)) => mixer.play(clip, 1., pitch),
            (Cue::Band { from, .. }, Some(clip)) => {
                mixer.silence(0.4);
                mixer.strike_up(clip, from);
            }
            (_, Some(clip)) => mixer.play(clip, 1., 1.),
        }
    }

    fn honk(&mut self) -> Option<Arc<Clip>> {
        fastrand::choice(&self.honks).cloned().or_else(|| self.clip(&format!("honk-{}", fastrand::u8(1..=4))))
    }

    fn clip(&mut self, name: &str) -> Option<Arc<Clip>> {
        self.file(&format!("sounds/{name}.mp3"))
    }

    fn file(&mut self, path: &str) -> Option<Arc<Clip>> {
        let read = || (self.files)(path).and_then(Clip::read).map(Arc::new);
        self.clips.entry(path.into()).or_insert_with(read).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::on_disk;

    fn loudest(mixer: &mut Mixer, seconds: f64) -> f32 {
        (0..(seconds * mixer.rate()) as usize).map(|_| mixer.next()[0].abs()).fold(0., f32::max)
    }

    #[test]
    fn every_cue_can_be_heard() {
        let mut booth = Booth::new(on_disk());
        let cues = [
            Cue::Clip { name: "wings".into(), level: 1. },
            Cue::Loop { name: "wind", level: 0.6, ease: 0.08 },
            Cue::Honk { pitch: 1.2 },
            Cue::Bellow,
            Cue::Peep,
            Cue::Thump { level: 1. },
            Cue::Splash,
            Cue::Band { tune: "polka", from: 2. },
        ];
        for cue in cues {
            let mixer = Mutex::new(Mixer::new(48_000., 0.));
            booth.play(Cue::Volume(0.5), &mixer);
            booth.play(cue.clone(), &mixer);
            let peak = loudest(&mut mixer.lock().unwrap(), 1.);
            assert!(peak > 0.005, "{cue:?}: {peak}");
        }
    }

    #[test]
    fn her_own_honks_replace_the_built_in_ones() {
        let files = on_disk();
        let mut booth = Booth::new(files.clone());
        booth.honks(vec![files("sounds/duck.mp3").unwrap()]);
        assert_eq!(booth.honk(), booth.honks.first().cloned());
    }

    #[test]
    fn both_tunes_come_with_their_beats() {
        for name in ["march", "polka"] {
            let beats = Tune::find(name, &on_disk()).unwrap().beats;
            assert!(beats.len() > 50 && beats.is_sorted());
        }
    }
}
