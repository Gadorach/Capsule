use super::AdxHeader;
use super::adx_filter::AdxFilter;
use crate::stream::Frame;

/// Number of samples in a block.
pub(super) const BLOCK_SAMPLES: usize = 32;
const SCALE_SIZE: usize = 2;
/// The other bits of the scale mark the end of the file.
const SCALE_MASK: u16 = 0x1fff;
const SAMPLE_BITS: u32 = 4;
const SAMPLE_MASK: u8 = 0x0f;
pub(super) const SAMPLE_MAXIMUM: f32 = 32768.0;

/// The last two samples of each channel, the newest first.
pub(super) type History = [[i32; 2]; 2];

/// Decodes the blocks of an ADX file.
#[derive(Debug)]
pub(super) struct AdxDecoder {
    filter: AdxFilter,
    is_mono: bool,
    /// Samples the next ones follow.
    pub(super) history: History,
}

impl AdxDecoder {
    pub(super) fn new(header: &AdxHeader) -> Self {
        Self {
            filter: AdxFilter::new(header.cutoff, header.rate),
            is_mono: header.channels == 1,
            history: History::default(),
        }
    }

    /// Decodes a frame, which must be the one after the last decoded.
    ///
    /// The blocks are the one of each channel, and the index is a position in each of them.
    pub(super) fn frame(&mut self, blocks: &[u8], index: usize) -> Frame {
        let left = self.sample(blocks, 0, index);
        let right = if self.is_mono {
            left
        } else {
            self.sample(&blocks[AdxHeader::BLOCK_SIZE..], 1, index)
        };
        [left, right].map(|sample| sample as f32 / SAMPLE_MAXIMUM)
    }

    fn sample(&mut self, block: &[u8], channel: usize, index: usize) -> i32 {
        let scale = i32::from(u16::from_be_bytes([block[0], block[1]]) & SCALE_MASK) + 1;
        let pair = block[SCALE_SIZE + index / 2];
        let code = if index.is_multiple_of(2) {
            pair >> SAMPLE_BITS
        } else {
            pair & SAMPLE_MASK
        };
        let history = &mut self.history[channel];
        let sample = signed(code) * scale + self.filter.predict(*history);
        let sample = sample.clamp(i16::MIN.into(), i16::MAX.into());
        *history = [sample, history[0]];
        sample
    }
}

/// The value of four bits, from -8 to 7.
const fn signed(code: u8) -> i32 {
    const SHIFT: u32 = u8::BITS - SAMPLE_BITS;
    (((code << SHIFT) as i8) >> SHIFT) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_have_a_sign() {
        assert_eq!([signed(0x7), signed(0x8), signed(0xf)], [7, -8, -1]);
    }
}
