use super::PendingSound;
use super::pending_sound::Arrival;
use super::resampler::Resampler;

/// Where the frames of a sound come from.
#[derive(Debug)]
pub(super) enum Source {
    /// The sound is still being read.
    Pending(PendingSound),
    /// The sound can be heard.
    Playing(Box<Resampler>),
}

/// How the mixer plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Playback {
    /// Number of frames in a second.
    pub(super) rate: u32,
    /// Whether the mixer waits for the sounds that are being read, instead of playing silence.
    pub(super) waits: bool,
}

/// What a source can do now.
#[derive(Debug)]
pub(super) enum Readiness<'a> {
    /// Nothing yet.
    Awaited,
    /// Give frames.
    Ready(&'a mut Resampler),
    /// Nothing any more.
    Over,
}

impl Source {
    /// Starts the sound if it has arrived.
    pub(super) fn prepare(&mut self, playback: Playback) -> Readiness<'_> {
        if let Self::Pending(sound) = self {
            match sound.receive(playback.waits) {
                Arrival::Awaited => return Readiness::Awaited,
                Arrival::Lost => return Readiness::Over,
                Arrival::Ready(stream) => {
                    *self = Self::Playing(Box::new(Resampler::new(stream, playback.rate)));
                }
            }
        }
        match self {
            Self::Playing(resampler) => {
                resampler.set_rate(playback.rate);
                Readiness::Ready(resampler)
            }
            Self::Pending(_) => Readiness::Awaited,
        }
    }
}
