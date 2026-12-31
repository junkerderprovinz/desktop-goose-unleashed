//! Plays over PulseAudio and PipeWire. The server picks the output and nobody asks it what that
//! output is like, because the crate cannot read the answer for an HDMI device with TrueHD.

use std::iter;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use pollster::block_on;
use pulseaudio::protocol::stream::{BufferAttr, StreamFlags};
use pulseaudio::protocol::{ChannelMap, PlaybackStreamParams, SampleFormat, SampleSpec};
use pulseaudio::{AsPlaybackSource, Client, ClientError, PlaybackStream};

use super::clip::Frame;

pub const RATE: u32 = 48_000;
/// 40 milliseconds in bytes. Left to itself, the server keeps two seconds of sound in advance.
const PERIOD: u32 = RATE / 25 * size_of::<Frame>() as u32;

/// Nothing without a server that answers within two seconds.
pub fn connect() -> Option<Client> {
    let (tell, told) = channel();
    thread::spawn(move || tell.send(Client::from_env(c"Desktop Goose Unleashed")));
    told.recv_timeout(Duration::from_secs(2)).ok()?.ok()
}

pub struct Stream(PlaybackStream);

impl Stream {
    /// Calls `ended` within a second of the server ending the stream, being gone or the stream being dropped.
    pub fn open(
        client: &Client,
        mut next: impl FnMut() -> Frame + Send + 'static,
        ended: impl FnOnce() + Send + 'static,
    ) -> Result<Self, ClientError> {
        let params = PlaybackStreamParams {
            sample_spec: SampleSpec { format: SampleFormat::Float32Le, channels: 2, sample_rate: RATE },
            channel_map: ChannelMap::stereo(),
            buffer_attr: BufferAttr {
                max_length: 2 * PERIOD,
                target_length: 2 * PERIOD,
                minimum_request_length: PERIOD,
                ..Default::default()
            },
            flags: StreamFlags { adjust_latency: true, ..Default::default() },
            ..Default::default()
        };
        let fill = move |bytes: &mut [u8]| {
            let samples = iter::repeat_with(&mut next).flatten();
            for (bytes, sample) in bytes.as_chunks_mut().0.iter_mut().zip(samples) {
                *bytes = sample.to_le_bytes();
            }
            bytes.len()
        };
        let stream = block_on(client.create_playback_stream(params, fill.as_playback_source()))?;
        let playing = stream.clone();
        thread::spawn(move || {
            // The crate says nothing when the server ends a stream.
            while block_on(playing.timing_info()).is_ok() {
                thread::sleep(Duration::from_secs(1));
            }
            ended();
        });
        Ok(Self(stream))
    }
}

impl Drop for Stream {
    /// The thread that waits for the end holds the stream as well, so it has to be told.
    fn drop(&mut self) {
        let _ = block_on(self.0.clone().delete());
    }
}
