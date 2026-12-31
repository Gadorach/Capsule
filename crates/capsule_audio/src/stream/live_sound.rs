use std::mem;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use super::{Frame, SoundStream};

/// Frames of silence played at once while the sound is late.
const SILENCE_LENGTH: usize = 256;

/// How a sound someone else makes little by little is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveFormat {
    /// Number of frames in a second.
    pub rate: u32,
    /// Whether the sound has one channel only.
    pub is_mono: bool,
    /// Number of frames that must be waiting for the sound to start, or to go on after it was late.
    ///
    /// Someone who always gives the frames this much in advance is heard in time again after any stop.
    pub lead: usize,
}

/// A sound whose frames someone else gives while it is played, in silence when they are late.
///
/// It is over once whoever gives the frames is gone.
#[derive(Debug)]
pub struct LiveSound {
    format: LiveFormat,
    frames: Receiver<Vec<Frame>>,
    /// Frames received while the sound waits for enough of them.
    waiting: Vec<Frame>,
    is_late: bool,
}

impl LiveSound {
    /// A sound, and what gives it its frames.
    #[must_use]
    pub fn new(format: LiveFormat) -> (Sender<Vec<Frame>>, Self) {
        let (sender, frames) = channel();
        let sound = Self {
            format,
            frames,
            waiting: Vec::new(),
            is_late: true,
        };
        (sender, sound)
    }
}

impl SoundStream for LiveSound {
    fn rate(&self) -> u32 {
        self.format.rate
    }

    fn is_mono(&self) -> bool {
        self.format.is_mono
    }

    fn decode(&mut self, frames: &mut Vec<Frame>) {
        let is_over = loop {
            match self.frames.try_recv() {
                Ok(mut part) => self.waiting.append(&mut part),
                Err(TryRecvError::Empty) => break false,
                Err(TryRecvError::Disconnected) => break true,
            }
        };
        self.is_late = if self.is_late {
            self.waiting.len() < self.format.lead
        } else {
            self.waiting.is_empty()
        };
        if is_over || !self.is_late {
            frames.append(&mut mem::take(&mut self.waiting));
        } else {
            frames.resize(frames.len() + SILENCE_LENGTH, Frame::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMAT: LiveFormat = LiveFormat {
        rate: 44_100,
        is_mono: false,
        lead: 3,
    };

    fn heard(sound: &mut LiveSound) -> Vec<f32> {
        let mut frames = Vec::new();
        sound.decode(&mut frames);
        frames.into_iter().map(|frame| frame[0]).collect()
    }

    #[test]
    fn a_late_sound_waits_until_it_is_in_advance_again() {
        let (sender, mut sound) = LiveSound::new(FORMAT);
        let silence = vec![0.0; SILENCE_LENGTH];
        let give = |values: &[f32]| {
            let frames = values.iter().map(|value| [*value; 2]).collect();
            sender.send(frames).expect("someone listens");
        };
        give(&[1.0, 2.0]);
        assert_eq!(heard(&mut sound), silence);
        give(&[3.0]);
        assert_eq!(heard(&mut sound), [1.0, 2.0, 3.0]);
        give(&[4.0]);
        assert_eq!(heard(&mut sound), [4.0]);
        assert_eq!(heard(&mut sound), silence);
        give(&[5.0]);
        assert_eq!(heard(&mut sound), silence);
        give(&[6.0, 7.0]);
        assert_eq!(heard(&mut sound), [5.0, 6.0, 7.0]);
    }

    #[test]
    fn a_sound_is_over_when_nobody_gives_it_anything() {
        let (sender, mut sound) = LiveSound::new(FORMAT);
        sender.send(vec![[1.0; 2]]).expect("someone listens");
        drop(sender);
        assert_eq!(heard(&mut sound), [1.0]);
        assert_eq!(heard(&mut sound), []);
    }
}
