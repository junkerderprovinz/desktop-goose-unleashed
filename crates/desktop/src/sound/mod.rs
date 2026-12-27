//! Plays what the goose wants to have heard. Only this file knows of a sound device.

mod booth;
mod clip;
mod mixer;
mod noise;
mod squash;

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
use mixer::Mixer;

/// With nothing to play for this long the sound device gets its rest.
const REST: Duration = Duration::from_secs(5);
/// After a device that could not be opened she stays silent for this long before she tries again.
const PATIENCE: Duration = Duration::from_secs(30);

enum Order {
    Cue(Cue),
    Honks(Vec<Vec<u8>>),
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

    /// Sound files with honks of the user's own.
    pub fn honks(&self, files: Vec<Vec<u8>>) {
        let _ = self.orders.send(Order::Honks(files));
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
    loop {
        let cue = match orders.recv_timeout(REST) {
            Ok(Order::Cue(cue)) => cue,
            Ok(Order::Honks(files)) => {
                booth.honks(files);
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {
                device.take_if(|device| device.is_idle());
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Cue::Volume(wanted) = cue {
            volume = wanted;
        }
        if device.take_if(|device| device.broken.load(Ordering::Relaxed)).is_some() {
            clock.set(None);
        }
        let ends = matches!(cue, Cue::Volume(_) | Cue::Silence { .. } | Cue::Loop { level: 0., .. });
        if !ends && volume == 0. {
            continue;
        }
        if !ends && device.is_none() && Instant::now() >= next {
            device = Device::open(volume, clock.clone());
            if device.is_none() {
                next = Instant::now() + PATIENCE;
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
    _stream: cpal::Stream,
}

impl Device {
    fn open(volume: f64, clock: Clock) -> Option<Self> {
        let device = cpal::default_host().default_output_device()?;
        let format = device.default_output_config().ok()?;
        let mixer = Arc::new(Mutex::new(Mixer::new(format.sample_rate().into(), volume)));
        let broken = Arc::new(AtomicBool::new(false));
        let link = Link { config: format.config(), mixer: mixer.clone(), broken: broken.clone(), clock };
        let stream = match format.sample_format() {
            SampleFormat::F32 => link.stream::<f32>(&device),
            SampleFormat::I16 => link.stream::<i16>(&device),
            SampleFormat::I32 => link.stream::<i32>(&device),
            _ => return None,
        };
        let stream = stream.ok()?;
        stream.play().ok()?;
        Some(Self { mixer, broken, _stream: stream })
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
        let broke = move |error: cpal::Error| {
            use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
            if !matches!(error.kind(), DeviceChanged | RealtimeDenied | Xrun) {
                self.broken.store(true, Ordering::Relaxed);
            }
        };
        device.build_output_stream(self.config, fill, broke, None)
    }
}
