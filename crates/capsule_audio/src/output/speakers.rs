use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{
    Device, ErrorKind, FromSample, I24, SampleFormat, SizedSample, Stream, StreamConfig,
    SupportedStreamConfig,
};

use super::OutputError;
use crate::mixer::SoundMixer;
use crate::stream::Frame;

/// The sound output, while it plays.
pub struct Speakers {
    is_lost: Arc<AtomicBool>,
    /// Plays until it is dropped.
    _stream: Stream,
}

impl fmt::Debug for Speakers {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Speakers")
            .field("is_lost", &self.is_lost)
            .finish_non_exhaustive()
    }
}

impl Speakers {
    pub(super) fn start(
        device: &Device,
        settings: &SupportedStreamConfig,
        mixer: Arc<Mutex<SoundMixer>>,
    ) -> Result<Self, OutputError> {
        let is_lost = Arc::new(AtomicBool::new(false));
        let output = Output {
            device,
            settings: settings.config(),
            mixer,
            is_lost: Arc::clone(&is_lost),
        };
        let stream = match settings.sample_format() {
            SampleFormat::I8 => output.start::<i8>(),
            SampleFormat::I16 => output.start::<i16>(),
            SampleFormat::I24 => output.start::<I24>(),
            SampleFormat::I32 => output.start::<i32>(),
            SampleFormat::U8 => output.start::<u8>(),
            SampleFormat::U16 => output.start::<u16>(),
            SampleFormat::U32 => output.start::<u32>(),
            SampleFormat::F32 => output.start::<f32>(),
            SampleFormat::F64 => output.start::<f64>(),
            format => return Err(OutputError::UnknownFormat { format }),
        };
        let stream = stream.map_err(OutputError::Refused)?;
        stream.play().map_err(OutputError::Refused)?;
        tracing::info!(
            rate = settings.sample_rate(),
            channels = settings.channels(),
            "the sound output plays"
        );
        Ok(Self {
            is_lost,
            _stream: stream,
        })
    }

    /// Whether the output has stopped, for example because it was unplugged.
    #[must_use]
    pub fn is_lost(&self) -> bool {
        self.is_lost.load(Ordering::Relaxed)
    }
}

/// What it takes to start an output.
struct Output<'a> {
    device: &'a Device,
    settings: StreamConfig,
    mixer: Arc<Mutex<SoundMixer>>,
    is_lost: Arc<AtomicBool>,
}

impl Output<'_> {
    fn start<S: SizedSample + FromSample<f32>>(self) -> Result<Stream, cpal::Error> {
        let channel_count = usize::from(self.settings.channels);
        let Self { mixer, is_lost, .. } = self;
        let mut frames = Vec::new();
        self.device.build_output_stream(
            self.settings,
            move |samples: &mut [S], _: &cpal::OutputCallbackInfo| {
                frames.resize(samples.len() / channel_count, Frame::default());
                match mixer.lock() {
                    Ok(mut mixer) => mixer.render(&mut frames),
                    Err(_) => frames.fill(Frame::default()),
                }
                spread(&frames, samples, channel_count);
            },
            move |error: cpal::Error| match error.kind() {
                ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied => {
                    tracing::debug!(%error, "the sound output goes on");
                }
                _ => {
                    tracing::warn!(%error, "the sound output is lost");
                    is_lost.store(true, Ordering::Relaxed);
                }
            },
            None,
        )
    }
}

/// Writes frames for an output that has any number of channels, the first two being the left and the right.
fn spread<S: SizedSample + FromSample<f32>>(frames: &[Frame], samples: &mut [S], channel_count: usize) {
    for (frame, channels) in frames.iter().zip(samples.chunks_exact_mut(channel_count)) {
        if let [only] = channels {
            *only = S::from_sample(f32::midpoint(frame[0], frame[1]));
            continue;
        }
        channels.fill(S::EQUILIBRIUM);
        for (channel, side) in channels.iter_mut().zip(frame) {
            *channel = S::from_sample(*side);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAMES: [Frame; 2] = [[0.5, -0.5], [1.0, 0.0]];

    #[test]
    fn a_single_channel_gets_both_sides() {
        let mut samples = [0.0; 2];
        spread(&FRAMES, &mut samples, 1);
        assert_eq!(samples, [0.0, 0.5]);
    }

    #[test]
    fn the_channels_after_the_first_two_are_silent() {
        let mut samples = [9.0; 6];
        spread(&FRAMES, &mut samples, 3);
        assert_eq!(samples, [0.5, -0.5, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn numbers_without_a_sign_have_their_silence_in_the_middle() {
        let mut samples = [0_u16; 3];
        spread(&[Frame::default()], &mut samples, 3);
        assert_eq!(samples, [0x8000; 3]);
    }
}
