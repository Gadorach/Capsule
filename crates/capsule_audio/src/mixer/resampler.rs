use crate::stream::{Frame, SoundStream};

/// Frames a frame between two others is computed from.
const WINDOW: usize = 4;
/// Position, in the window, of the frame before the current moment.
const CURRENT: usize = 1;
/// Frames of the window after the current one.
const AHEAD: usize = WINDOW - 1 - CURRENT;

/// Plays a sound at the rate of the mixer.
#[derive(Debug)]
pub(super) struct Resampler {
    stream: Box<dyn SoundStream>,
    /// Frames of the sound for one of the mixer.
    step: f64,
    /// Way from the current frame of the window to the next one, from 0 to 1.
    share: f64,
    window: [Frame; WINDOW],
    decoded: Vec<Frame>,
    /// The first decoded frame that has not entered the window.
    next: usize,
    /// Silent frames in the window, which come after the last one of the sound.
    silent: usize,
}

impl Resampler {
    pub(super) fn new(stream: Box<dyn SoundStream>, rate: u32) -> Self {
        let mut resampler = Self {
            step: 0.0,
            share: 0.0,
            window: [Frame::default(); WINDOW],
            decoded: Vec::new(),
            next: 0,
            silent: 0,
            stream,
        };
        resampler.set_rate(rate);
        for _ in 0..=AHEAD {
            resampler.shift();
        }
        resampler
    }

    /// Follows a mixer that changes how many frames it gives for a second.
    pub(super) fn set_rate(&mut self, rate: u32) {
        self.step = f64::from(self.stream.rate()) / f64::from(rate);
    }

    pub(super) fn is_mono(&self) -> bool {
        self.stream.is_mono()
    }

    /// Makes the window go to the next frame, silence following the last one.
    fn shift(&mut self) {
        if self.next == self.decoded.len() {
            self.decoded.clear();
            self.next = 0;
            self.stream.decode(&mut self.decoded);
        }
        self.window.rotate_left(1);
        self.window[WINDOW - 1] = match self.decoded.get(self.next) {
            Some(frame) => {
                self.next += 1;
                *frame
            }
            None => {
                self.silent += 1;
                Frame::default()
            }
        };
    }
}

impl Iterator for Resampler {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        while self.share >= 1.0 {
            self.share -= 1.0;
            self.shift();
        }
        if self.silent > AHEAD {
            return None;
        }
        let share = self.share as f32;
        self.share += self.step;
        Some(std::array::from_fn(|side| {
            curve(self.window.map(|frame| frame[side]), share)
        }))
    }
}

/// The curve through the two samples in the middle, which goes there in the direction of their neighbours.
fn curve([before, from, to, after]: [f32; WINDOW], share: f32) -> f32 {
    let slope = (to - before) / 2.0;
    let next_slope = (after - from) / 2.0;
    let gap = from - to;
    let cubic = 2.0 * gap + slope + next_slope;
    let square = -3.0 * gap - 2.0 * slope - next_slope;
    ((cubic * share + square) * share + slope) * share + from
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sound that goes up by one at each frame.
    #[derive(Debug)]
    struct Slope {
        rate: u32,
        left: u32,
    }

    impl SoundStream for Slope {
        fn rate(&self) -> u32 {
            self.rate
        }

        fn is_mono(&self) -> bool {
            true
        }

        fn decode(&mut self, frames: &mut Vec<Frame>) {
            if self.left > 0 {
                frames.push([self.left as f32; 2]);
                self.left -= 1;
            }
        }
    }

    fn play(rate: u32, frames: u32) -> Vec<f32> {
        let stream = Box::new(Slope { rate, left: frames });
        Resampler::new(stream, 100).map(|frame| frame[0]).collect()
    }

    #[test]
    fn a_sound_at_the_rate_of_the_mixer_does_not_change() {
        assert_eq!(play(100, 5), [5.0, 4.0, 3.0, 2.0, 1.0]);
    }

    #[test]
    fn a_slower_sound_gets_frames_in_between() {
        let frames = play(50, 6);
        assert_eq!(frames.len(), 12);
        assert_eq!(frames[2..7], [5.0, 4.5, 4.0, 3.5, 3.0]);
    }

    #[test]
    fn a_faster_sound_loses_frames() {
        assert_eq!(play(200, 6), [6.0, 4.0, 2.0]);
    }

    #[test]
    fn a_sound_without_any_frame_is_over() {
        assert_eq!(play(100, 0), []);
    }
}
