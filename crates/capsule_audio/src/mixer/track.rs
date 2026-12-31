use std::f32::consts::FRAC_1_SQRT_2;

use super::PendingSound;
use super::ramp::Ramp;
use super::source::{Playback, Readiness, Source};
use crate::stream::Frame;

/// Share of a sound with one channel that each side receives, so that it is as loud as in two channels.
const CENTRE_SHARE: f32 = FRAC_1_SQRT_2;

/// A sound that waits for the end of the one before it.
#[derive(Debug)]
struct NextSound {
    sound: PendingSound,
    volume: f32,
    /// How long it takes to be fully heard.
    frames: f32,
}

/// Plays one long sound at a time, such as the music.
#[derive(Debug)]
pub(super) struct Track {
    source: Option<Source>,
    /// How loud the sound is when nothing fades it.
    volume: f32,
    /// Share of that volume that is heard.
    fade: Ramp,
    /// Share of that sound that is heard, whatever it is, nothing going on once there is none.
    presence: Ramp,
    ends_when_silent: bool,
    /// What plays once the sound has ended.
    next: Option<NextSound>,
}

impl Track {
    pub(super) const fn new() -> Self {
        Self {
            source: None,
            volume: 0.0,
            fade: Ramp::still(0.0),
            presence: Ramp::still(1.0),
            ends_when_silent: false,
            next: None,
        }
    }

    /// Plays a sound instead of the current one.
    pub(super) fn play(&mut self, sound: PendingSound, volume: f32) {
        *self = Self {
            source: Some(Source::Pending(sound)),
            volume,
            fade: Ramp::still(1.0),
            presence: self.presence.settled(),
            ends_when_silent: false,
            next: None,
        };
    }

    /// Plays another sound once the current one has faded in some frames, which the new one also takes to be fully heard.
    pub(super) fn change(&mut self, sound: PendingSound, volume: f32, frames: f32) {
        self.fade(0.0, frames, true);
        self.next = Some(NextSound {
            sound,
            volume,
            frames,
        });
        if self.source.is_none() {
            self.end();
        }
    }

    /// Ends the current sound, whose place the next one takes.
    fn end(&mut self) {
        self.source = None;
        if let Some(next) = self.next.take() {
            self.play(next.sound, next.volume);
            self.fade = Ramp::still(0.0);
            self.fade.go_to(1.0, next.frames);
        }
    }

    /// Goes to a share of the volume in some frames, which ends the sound if it is asked for.
    ///
    /// Nothing holds back a sound that is ending, and one that has not started or that waits never does.
    pub(super) fn fade(&mut self, share: f32, frames: f32, ends: bool) {
        if ends {
            self.next = None;
        }
        if ends && (!self.has_started() || self.presence.is_silent()) {
            self.source = None;
        } else if ends || !self.ends_when_silent {
            self.fade.go_to(share, frames);
            self.ends_when_silent = ends;
        }
    }

    /// Makes the sounds wait where they are once they have faded in some frames, or go on.
    ///
    /// What has not started is heard in full as soon as nothing waits any more.
    pub(super) fn wait(&mut self, waits: bool, frames: f32) {
        let share = if waits { 0.0 } else { 1.0 };
        if self.has_started() {
            self.presence.go_to(share, frames);
        } else {
            self.presence = Ramp::still(share);
        }
    }

    const fn has_started(&self) -> bool {
        matches!(self.source, Some(Source::Playing(_)))
    }

    /// Adds the next frames of the sound to others.
    pub(super) fn render(&mut self, frames: &mut [Frame], level: f32, playback: Playback) {
        if self.presence.is_silent() {
            return;
        }
        let Some(source) = &mut self.source else {
            return;
        };
        let resampler = match source.prepare(playback) {
            Readiness::Awaited => return,
            Readiness::Ready(resampler) => resampler,
            Readiness::Over => {
                self.end();
                return;
            }
        };
        let level = level * self.volume * if resampler.is_mono() { CENTRE_SHARE } else { 1.0 };
        for frame in frames {
            let is_ended = self.ends_when_silent && self.fade.is_silent();
            let Some(sound) = resampler.next().filter(|_| !is_ended) else {
                self.end();
                return;
            };
            let volume = self.fade.advance() * self.presence.advance() * level;
            frame[0] += sound[0] * volume;
            frame[1] += sound[1] * volume;
        }
    }
}
