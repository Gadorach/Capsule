use std::sync::Arc;

use super::sample_information::{FILTER_COUNT, SampleInformation};
use crate::stream::{Frame, SoundStream};

/// Number of half-bytes in a block, the first two of which are its header.
const BLOCK_LENGTH: usize = 16;
const BLOCK_HEADER_LENGTH: usize = 2;
const BLOCK_SAMPLES: usize = BLOCK_LENGTH - BLOCK_HEADER_LENGTH;
const HALF_BYTE_BITS: u32 = 4;
const HALF_BYTE_MASK: u8 = 0x0f;
/// Number of bits after the point in the filters.
const FRACTION_BITS: u32 = 11;
const HALF: i32 = 1 << (FRACTION_BITS - 1);
const SAMPLE_MAXIMUM: f32 = 32768.0;

/// Decodes a sound of a bank.
#[derive(Debug)]
pub struct SampleStream {
    samples: Arc<[u8]>,
    sound: SampleInformation,
    /// The next half-byte, or nothing once the sound is over.
    position: Option<usize>,
    history: [i32; 2],
}

impl SampleStream {
    pub(super) fn new(samples: Arc<[u8]>, sound: SampleInformation) -> Self {
        Self {
            samples,
            position: Some(sound.first),
            history: sound.history.map(i32::from),
            sound,
        }
    }

    /// The byte after the last one of a sound.
    pub(super) const fn end(sound: &SampleInformation) -> usize {
        let last = if sound.first > sound.last {
            sound.first
        } else {
            sound.last
        };
        sound.offset + last / 2 + 1
    }

    fn half_byte(&self, position: usize) -> u8 {
        let pair = self.samples[self.sound.offset + position / 2];
        if position.is_multiple_of(2) {
            pair >> HALF_BYTE_BITS
        } else {
            pair & HALF_BYTE_MASK
        }
    }

    /// Decodes the sample at a position, which must be the one after the last decoded.
    fn sample(&mut self, position: usize) -> i32 {
        let block = position - position % BLOCK_LENGTH;
        let filter = self.sound.filters[usize::from(self.half_byte(block)) % FILTER_COUNT];
        let scale = u32::from(self.half_byte(block + 1));
        let code = signed(self.half_byte(position)) << scale;
        let [last, before_last] = self.history;
        let predicted = i32::from(filter[0]) * last + i32::from(filter[1]) * before_last;
        let sample = ((code << FRACTION_BITS) + predicted + HALF) >> FRACTION_BITS;
        let sample = sample.clamp(i16::MIN.into(), i16::MAX.into());
        self.history = [sample, last];
        sample
    }

    /// Goes to the next sample, over the headers and back to the repeated part.
    fn step(&mut self, position: usize) {
        if position < self.sound.last {
            let next = position + 1;
            let is_header = next.is_multiple_of(BLOCK_LENGTH);
            self.position = Some(if is_header {
                next + BLOCK_HEADER_LENGTH
            } else {
                next
            });
            return;
        }
        self.position = self.sound.repeat_start;
        self.history = self.sound.repeat_history.map(i32::from);
    }
}

/// The value of four bits, from -8 to 7.
const fn signed(code: u8) -> i32 {
    const SHIFT: u32 = u8::BITS - HALF_BYTE_BITS;
    (((code << SHIFT) as i8) >> SHIFT) as i32
}

impl SoundStream for SampleStream {
    fn rate(&self) -> u32 {
        self.sound.rate
    }

    fn is_mono(&self) -> bool {
        true
    }

    fn decode(&mut self, frames: &mut Vec<Frame>) {
        for _ in 0..BLOCK_SAMPLES {
            let Some(position) = self.position else {
                return;
            };
            let sample = self.sample(position) as f32 / SAMPLE_MAXIMUM;
            self.step(position);
            frames.push([sample; 2]);
        }
    }
}
