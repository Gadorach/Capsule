use std::sync::mpsc::Sender;

use capsule_audio::stream::{Frame, LiveFormat, LiveSound};

use super::film_part::SoundPart;

/// Ticks the sound is given in advance, more than what the speakers and a slow picture take.
const LEAD_TICKS: u64 = 6;

/// Gives the sound of a film to the speakers, in time with the pictures.
#[derive(Debug)]
pub(super) struct FilmSound {
    rate: u32,
    speakers: Sender<Vec<Frame>>,
    /// Frames that come after those the speakers have.
    waiting: Vec<Frame>,
    /// Number of frames the speakers have received.
    given: u64,
}

impl FilmSound {
    /// The sound of a film, and what the speakers play.
    pub(super) fn new(part: SoundPart, tick_rate: u32) -> (Self, LiveSound) {
        let format = LiveFormat {
            rate: part.rate,
            is_mono: part.is_mono,
            lead: usize::try_from(frames_in(LEAD_TICKS, part.rate, tick_rate)).unwrap_or(usize::MAX),
        };
        let (speakers, sound) = LiveSound::new(format);
        let sound_of_film = Self {
            rate: part.rate,
            speakers,
            waiting: part.frames,
            given: 0,
        };
        (sound_of_film, sound)
    }

    pub(super) fn add(&mut self, mut part: SoundPart) {
        self.waiting.append(&mut part.frames);
    }

    /// Whether the speakers can receive what they need at some tick.
    pub(super) fn is_ready(&self, tick: u64, tick_rate: u32) -> bool {
        self.missing(tick, tick_rate) <= self.waiting.len()
    }

    /// Gives the speakers what they need at some tick.
    pub(super) fn give(&mut self, tick: u64, tick_rate: u32) {
        let count = self.missing(tick, tick_rate).min(self.waiting.len());
        let frames: Vec<Frame> = self.waiting.drain(..count).collect();
        self.given += count as u64;
        // The sound may have been replaced by another one.
        drop(self.speakers.send(frames));
    }

    fn missing(&self, tick: u64, tick_rate: u32) -> usize {
        let wanted = frames_in(tick + LEAD_TICKS, self.rate, tick_rate);
        usize::try_from(wanted.saturating_sub(self.given)).unwrap_or(usize::MAX)
    }
}

/// Number of frames in some ticks.
fn frames_in(ticks: u64, rate: u32, tick_rate: u32) -> u64 {
    let frames = ticks * u64::from(rate);
    frames.checked_div(u64::from(tick_rate)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use capsule_audio::stream::SoundStream;

    use super::*;

    fn part(count: usize) -> SoundPart {
        SoundPart {
            rate: 600,
            is_mono: false,
            frames: vec![[0.5; 2]; count],
        }
    }

    #[test]
    fn the_speakers_are_always_in_advance() {
        let (mut sound, mut heard) = FilmSound::new(part(50), 60);
        assert!(!sound.is_ready(0, 60));
        sound.add(part(20));
        assert!(sound.is_ready(0, 60) && sound.is_ready(1, 60) && !sound.is_ready(2, 60));
        sound.give(0, 60);
        let mut frames = Vec::new();
        heard.decode(&mut frames);
        assert_eq!(frames, vec![[0.5; 2]; 60]);
        sound.give(1, 60);
        sound.give(2, 60);
        frames.clear();
        heard.decode(&mut frames);
        assert_eq!(frames.len(), 10);
        sound.add(part(20));
        sound.give(3, 60);
        frames.clear();
        heard.decode(&mut frames);
        assert_eq!(frames.len(), 20);
    }
}
