//! Plays what the goose wants to have heard. Only this file knows of a sound device.

mod booth;
mod clip;
mod mixer;
mod noise;
#[cfg(target_os = "linux")]
mod pulse;
mod squash;

use std::any::Any;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};
use goose_core::{Beat, Cue};

use crate::files::Files;
use booth::{Booth, Tune};
use clip::Clip;
use mixer::Mixer;

/// With nothing to play for this long the sound device gets its rest.
const REST: Duration = Duration::from_secs(5);
/// After a device that could not be opened she stays silent for this long before she tries again.
const PATIENCE: Duration = Duration::from_secs(30);

enum Order {
    Cue(Cue),
    Honks(Vec<Arc<Clip>>),
    /// Somebody wants to hear something at once, so a device that failed gets another try.
    Test,
}

pub struct Speaker {
    orders: Sender<Order>,
    files: Files,
    beats: Vec<f64>,
    clock: Clock,
}

impl Speaker {
    pub fn new(files: Files) -> Self {
        let (orders, heard) = channel();
        let clock = Clock::default();
        let (booth, hand) = (Booth::new(files.clone()), clock.clone());
        thread::spawn(move || work(&heard, booth, &hand));
        Self { orders, files, beats: vec![], clock }
    }

    pub fn play(&mut self, cue: Cue) {
        if let Cue::Band { tune, .. } = cue {
            self.beats = Tune::find(tune, &self.files).map(|tune| tune.beats).unwrap_or_default();
        }
        let _ = self.orders.send(Order::Cue(cue));
    }

    /// Takes sound files with honks of the user's own and returns which of them nobody can play.
    pub fn honks(&self, files: Vec<Vec<u8>>) -> Vec<usize> {
        let clips: Vec<_> = files.into_iter().map(|file| Clip::read(file).map(Arc::new)).collect();
        let unheard = clips.iter().enumerate().filter(|(_, clip)| clip.is_none()).map(|(i, _)| i).collect();
        let _ = self.orders.send(Order::Honks(clips.into_iter().flatten().collect()));
        unheard
    }

    pub fn test(&self) {
        let _ = self.orders.send(Order::Test);
    }

    /// How far the band has come, or nothing while none is heard.
    pub fn band(&self) -> Option<Beat> {
        Beat::at(self.clock.get()?, &self.beats)
    }
}

/// The second of the tune that is being played.
#[derive(Clone)]
struct Clock(Arc<AtomicU64>);

impl Default for Clock {
    fn default() -> Self {
        Self(Arc::new(f64::NAN.to_bits().into()))
    }
}

impl Clock {
    fn set(&self, second: Option<f64>) {
        self.0.store(second.unwrap_or(f64::NAN).to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> Option<f64> {
        Some(f64::from_bits(self.0.load(Ordering::Relaxed))).filter(|second| !second.is_nan())
    }
}

fn work(orders: &Receiver<Order>, mut booth: Booth, clock: &Clock) {
    let mut device: Option<Device> = None;
    let mut volume = 0.;
    let mut next = Instant::now();
    let mut complained = false;
    loop {
        let cue = match orders.recv_timeout(REST) {
            Ok(Order::Cue(cue)) => cue,
            Ok(Order::Honks(honks)) => {
                booth.honks(honks);
                if let Some(device) = &device {
                    device.mixer.lock().unwrap().hush();
                }
                continue;
            }
            Ok(Order::Test) => {
                next = Instant::now();
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {
                device.take_if(|device| device.is_idle() || device.is_broken());
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Cue::Volume(wanted) = cue {
            volume = wanted;
        }
        device.take_if(|device| device.is_broken());
        let ends = matches!(cue, Cue::Volume(_) | Cue::Silence { .. } | Cue::Loop { level: 0., .. });
        if !ends && volume == 0. {
            continue;
        }
        if !ends && device.is_none() && Instant::now() >= next {
            match Device::open(volume, clock.clone()) {
                Ok(open) => (device, complained) = (Some(open), false),
                Err(e) => {
                    next = Instant::now() + PATIENCE;
                    if !complained {
                        eprintln!("no sound: {e}");
                    }
                    complained = true;
                }
            }
        }
        if let Some(device) = &device {
            booth.play(cue, &device.mixer);
        }
    }
}

struct Device {
    mixer: Arc<Mutex<Mixer>>,
    broken: Arc<AtomicBool>,
    _stream: Box<dyn Any>,
}

impl Device {
    fn open(volume: f64, clock: Clock) -> Result<Self, Box<dyn std::error::Error>> {
        #[cfg(target_os = "linux")]
        if let Some(server) = pulse::connect() {
            return Self::on(&server, volume, clock);
        }
        let device = cpal::default_host().default_output_device().ok_or("there is no output device")?;
        let format = device.default_output_config()?;
        let mixer = Arc::new(Mutex::new(Mixer::new(format.sample_rate().into(), volume)));
        let broken = Arc::new(AtomicBool::new(false));
        let link = Link { config: format.config(), mixer: mixer.clone(), broken: broken.clone(), clock };
        let stream = match format.sample_format() {
            SampleFormat::F32 => link.stream::<f32>(&device),
            SampleFormat::I16 => link.stream::<i16>(&device),
            SampleFormat::I32 => link.stream::<i32>(&device),
            other => return Err(format!("the device wants {other}").into()),
        }?;
        stream.play()?;
        Ok(Self { mixer, broken, _stream: Box::new(stream) })
    }

    #[cfg(target_os = "linux")]
    fn on(server: &pulseaudio::Client, volume: f64, clock: Clock) -> Result<Self, Box<dyn std::error::Error>> {
        let mixer = Arc::new(Mutex::new(Mixer::new(pulse::RATE.into(), volume)));
        let broken = Arc::new(AtomicBool::new(false));
        let (source, beat) = (mixer.clone(), clock.clone());
        let next = move || {
            let mut mixer = source.lock().unwrap();
            let frame = mixer.next();
            beat.set(mixer.band());
            frame
        };
        let end = broken.clone();
        let stream = pulse::Stream::open(server, next, move || fail(&end, &clock))?;
        Ok(Self { mixer, broken, _stream: Box::new(stream) })
    }

    fn is_broken(&self) -> bool {
        self.broken.load(Ordering::Relaxed)
    }

    fn is_idle(&self) -> bool {
        self.mixer.lock().unwrap().is_idle()
    }
}

struct Link {
    config: cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
    broken: Arc<AtomicBool>,
    clock: Clock,
}

impl Link {
    fn stream<T: SizedSample + FromSample<f32>>(self, device: &cpal::Device) -> Result<cpal::Stream, cpal::Error> {
        let channels = usize::from(self.config.channels);
        let clock = self.clock.clone();
        let broke = move |error: cpal::Error| note(error.kind(), &self.broken, &clock);
        let fill = move |samples: &mut [T], _: &cpal::OutputCallbackInfo| {
            let mut mixer = self.mixer.lock().unwrap();
            for frame in samples.chunks_mut(channels) {
                let [left, right] = mixer.next();
                if let [only] = frame {
                    *only = T::from_sample((left + right) / 2.);
                    continue;
                }
                frame.fill(T::EQUILIBRIUM);
                frame[0] = T::from_sample(left);
                frame[1] = T::from_sample(right);
            }
            self.clock.set(mixer.band());
        };
        device.build_output_stream(self.config, fill, broke, None)
    }
}

fn note(error: cpal::ErrorKind, broken: &AtomicBool, clock: &Clock) {
    use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    if !matches!(error, DeviceChanged | RealtimeDenied | Xrun) {
        fail(broken, clock);
    }
}

/// A clock nobody moves on would hold up the dance, so without a device there is no band.
fn fail(broken: &AtomicBool, clock: &Clock) {
    clock.set(None);
    broken.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::on_disk;

    #[test]
    fn files_without_a_sound_in_them_are_named() {
        let files = on_disk();
        let duck = files("sounds/duck.mp3").unwrap();
        let speaker = Speaker::new(files);
        assert_eq!(speaker.honks(vec![b"not a sound".to_vec(), duck, vec![]]), [0, 2]);
    }

    #[test]
    fn the_band_ends_with_its_device() {
        let (broken, clock) = (AtomicBool::new(false), Clock::default());
        clock.set(Some(3.));
        note(cpal::ErrorKind::Xrun, &broken, &clock);
        assert_eq!((clock.get(), broken.load(Ordering::Relaxed)), (Some(3.), false));
        note(cpal::ErrorKind::DeviceNotAvailable, &broken, &clock);
        assert_eq!((clock.get(), broken.load(Ordering::Relaxed)), (None, true));
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs PulseAudio"]
    fn a_sound_is_heard_at_once() {
        let _device = Device::open(1., Clock::default()).unwrap();
        thread::sleep(Duration::from_secs(1));
        let list = std::process::Command::new("pactl").args(["list", "sink-inputs"]).env("LC_ALL", "C").output().unwrap();
        let list = String::from_utf8(list.stdout).unwrap();
        let delay = list.split("Buffer Latency: ").nth(1).and_then(|rest| rest.split(' ').next()).unwrap();
        assert!(delay.parse::<u32>().unwrap() < 150_000, "{delay} microseconds");
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs PulseAudio"]
    fn an_output_that_goes_away_breaks_the_device() {
        let device = Device::open(1., Clock::default()).unwrap();
        assert!(!device.is_broken());
        let gone = std::process::Command::new("pactl").args(["unload-module", "module-null-sink"]).status().unwrap();
        thread::sleep(Duration::from_secs(2));
        assert!(gone.success() && device.is_broken());
    }
}
