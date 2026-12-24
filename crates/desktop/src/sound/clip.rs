use std::io::Cursor;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::{FormatOptions, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Left and right at one moment.
pub type Frame = [f32; 2];

#[derive(Clone, Debug, PartialEq)]
pub struct Clip {
    pub rate: f64,
    pub frames: Vec<Frame>,
}

impl Clip {
    pub fn read(file: Vec<u8>) -> Option<Self> {
        let source = MediaSourceStream::new(Box::new(Cursor::new(file)), Default::default());
        let probe = symphonia::default::get_probe();
        let mut format = probe.probe(&Hint::new(), source, FormatOptions::default(), MetadataOptions::default()).ok()?;
        let track = format.default_track(TrackType::Audio)?;
        let id = track.id;
        let how = track.codec_params.as_ref()?.audio()?.clone();
        let mut decoder = symphonia::default::get_codecs().make_audio_decoder(&how, &AudioDecoderOptions::default()).ok()?;
        let mut clip = Self { rate: how.sample_rate?.into(), frames: vec![] };
        let mut samples: Vec<f32> = vec![];
        while let Ok(Some(packet)) = format.next_packet() {
            if packet.track_id != id {
                continue;
            }
            // A damaged piece in the middle is no reason to lose the rest.
            let Ok(piece) = decoder.decode(&packet) else { continue };
            let channels = piece.spec().channels().count();
            samples.resize(piece.samples_interleaved(), 0.);
            piece.copy_to_slice_interleaved(&mut samples);
            clip.frames.extend(samples.chunks_exact(channels).map(|frame| [frame[0], frame[(channels - 1).min(1)]]));
        }
        (!clip.frames.is_empty()).then_some(clip)
    }

    pub fn seconds(&self) -> f64 {
        self.frames.len() as f64 / self.rate
    }

    /// The sound at a place between two frames.
    pub fn at(&self, place: f64) -> Frame {
        let i = place as usize;
        let Some(&here) = self.frames.get(i) else { return [0.; 2] };
        let next = self.frames.get(i + 1).copied().unwrap_or(here);
        let past = place.fract() as f32;
        [here[0] + (next[0] - here[0]) * past, here[1] + (next[1] - here[1]) * past]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::on_disk;

    #[test]
    fn every_clip_can_be_read() {
        let files = on_disk();
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/sounds");
        let mut read = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            if !name.ends_with(".mp3") {
                continue;
            }
            let clip = Clip::read(files(&format!("sounds/{name}")).unwrap()).unwrap();
            let loudest = clip.frames.iter().map(|f| f[0].abs()).fold(0., f32::max);
            assert!(clip.seconds() > 0.05 && loudest > 0.02, "{name}: {} s, {loudest}", clip.seconds());
            read += 1;
        }
        assert!(read > 40);
    }

    #[test]
    fn a_honk_may_be_of_any_usual_kind() {
        let kinds: [&[u8]; 3] = [include_bytes!("kinds/duck.flac"), include_bytes!("kinds/duck.m4a"), include_bytes!("kinds/duck.ogg")];
        for (i, file) in kinds.into_iter().enumerate() {
            assert!(Clip::read(file.to_vec()).is_some_and(|clip| clip.seconds() > 0.05), "{i}");
        }
    }

    #[test]
    fn a_place_between_two_frames_is_a_bit_of_both() {
        let clip = Clip { rate: 1., frames: vec![[0., 1.], [1., 0.]] };
        assert_eq!((clip.at(0.25), clip.at(1.5), clip.at(2.)), ([0.25, 0.75], [1., 0.], [0., 0.]));
    }
}
