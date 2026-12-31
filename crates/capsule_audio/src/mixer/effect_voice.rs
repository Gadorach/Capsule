use super::ramp::Ramp;
use super::source::{Playback, Readiness, Source};
use super::{EffectLayer, EffectOrigin};
use crate::stream::Frame;

/// How long a sound takes to fade when another one takes its channel, in seconds.
const CUT_LENGTH: f32 = 0.03;

/// Plays one of the sounds a short sound is made of.
#[derive(Debug)]
pub(super) struct EffectVoice {
    source: Source,
    sound: usize,
    owner: usize,
    channel: Option<usize>,
    priority: u8,
    pan: f32,
    volume: f32,
    /// Goes from 1 to 0 once the sound is ended.
    envelope: Ramp,
    /// Length of that fade, in seconds.
    release: f32,
}

impl EffectVoice {
    pub(super) fn new(sound: usize, origin: EffectOrigin, layer: EffectLayer) -> Self {
        Self {
            source: Source::Pending(layer.sound),
            sound,
            owner: origin.owner,
            channel: layer.channel,
            priority: layer.priority,
            pan: (origin.pan + layer.pan).clamp(-1.0, 1.0),
            volume: origin.volume * layer.volume,
            envelope: Ramp::still(1.0),
            release: layer.release.as_secs_f32(),
        }
    }

    /// Whether it is on a channel of someone.
    pub(super) fn is_on(&self, channel: Option<usize>, owner: usize) -> bool {
        channel.is_some() && self.channel == channel && self.owner == owner
    }

    /// Whether it belongs to a sound of someone.
    pub(super) const fn is_from(&self, sound: usize, owner: usize) -> bool {
        self.sound == sound && self.owner == owner
    }

    pub(super) const fn priority(&self) -> u8 {
        self.priority
    }

    /// Leaves its channel to another sound.
    pub(super) fn cut(&mut self, rate: u32) {
        self.envelope.go_to(0.0, CUT_LENGTH * rate as f32);
    }

    /// Fades as the sound itself wants it.
    pub(super) fn end(&mut self, rate: u32) {
        self.envelope.go_to(0.0, self.release * rate as f32);
    }

    /// Adds the next frames of the sound to others, and tells whether there are more.
    pub(super) fn render(&mut self, frames: &mut [Frame], level: f32, playback: Playback) -> bool {
        let resampler = match self.source.prepare(playback) {
            Readiness::Awaited => return !self.envelope.is_silent(),
            Readiness::Ready(resampler) => resampler,
            Readiness::Over => return false,
        };
        let sides = sides(self.pan, resampler.is_mono());
        let volumes = sides.map(|side| side * self.volume * level);
        for frame in frames {
            if self.envelope.is_silent() {
                return false;
            }
            let Some(sound) = resampler.next() else {
                return false;
            };
            let envelope = self.envelope.advance();
            frame[0] += sound[0] * volumes[0] * envelope;
            frame[1] += sound[1] * volumes[1] * envelope;
        }
        true
    }
}

/// Share of a sound that each side receives.
///
/// The console gives half of a sound with one channel to each side when it is in the middle.
fn sides(pan: f32, is_mono: bool) -> [f32; 2] {
    let shares = [1.0 - pan, 1.0 + pan];
    if is_mono {
        shares.map(|share| share / 2.0)
    } else {
        shares.map(|share| share.min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_with_one_channel_moves_from_one_side_to_the_other() {
        assert_eq!(sides(-1.0, true), [1.0, 0.0]);
        assert_eq!(sides(0.0, true), [0.5, 0.5]);
        assert_eq!(sides(1.0, true), [0.0, 1.0]);
    }

    #[test]
    fn a_sound_with_two_channels_keeps_them() {
        assert_eq!(sides(0.0, false), [1.0, 1.0]);
        assert_eq!(sides(0.5, false), [0.5, 1.0]);
    }
}
