use super::inverse_transform::{SIDE, inverse_transform};
use crate::video::PictureError;
use crate::video::bits::BitReader;
use crate::video::codes::{Coefficient, PictureCodes};
use crate::video::frame::{Plane, Square};
use crate::video::header::{BLOCK_LENGTH, QuantiserMatrix, ZIGZAG};

/// What a coefficient is divided by once it has been multiplied.
const QUANTISER_DIVISOR: i32 = 16;
/// What the average of a block is divided by to be a pixel.
const AVERAGE_DIVISOR: i32 = 8;
const LOWEST_COEFFICIENT: i32 = -2048;
const HIGHEST_COEFFICIENT: i32 = 2047;

/// Coefficients that are written after their code: the zeros before them, then themselves.
const ZEROS_BITS: u32 = 6;
const SHORT_BITS: u32 = 8;
/// Values that tell that a coefficient goes on with a longer one.
const LONG_POSITIVE: i32 = 0;
const LONG_NEGATIVE: i32 = 128;
const SHORT_RANGE: i32 = 256;

/// What the coefficients of a block are multiplied by.
#[derive(Debug, Clone, Copy)]
pub(in crate::video) struct Quantiser<'a> {
    pub(in crate::video) scale: i32,
    pub(in crate::video) matrix: &'a QuantiserMatrix,
}

/// A block, as the sum of its frequencies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::video) struct Block {
    frequencies: [i32; BLOCK_LENGTH],
    /// Whether every pixel has the same value.
    is_flat: bool,
}

impl Block {
    /// Reads a block that is made of nothing else, whose average is already known.
    pub(in crate::video) fn read_whole(
        bits: &mut BitReader,
        codes: &PictureCodes,
        quantiser: Quantiser,
        average: i32,
    ) -> Result<Self, PictureError> {
        let mut block = Self::empty();
        block.frequencies[0] = average;
        block.read(bits, codes, quantiser, 1)?;
        Ok(block)
    }

    /// Reads a block that changes what comes from another picture.
    pub(in crate::video) fn read_change(
        bits: &mut BitReader,
        codes: &PictureCodes,
        quantiser: Quantiser,
    ) -> Result<Self, PictureError> {
        let mut block = Self::empty();
        block.read(bits, codes, quantiser, 0)?;
        Ok(block)
    }

    const fn empty() -> Self {
        Self {
            frequencies: [0; BLOCK_LENGTH],
            is_flat: true,
        }
    }

    /// Reads the coefficients from some position on, a change starting at the first one.
    fn read(
        &mut self,
        bits: &mut BitReader,
        codes: &PictureCodes,
        quantiser: Quantiser,
        first: usize,
    ) -> Result<(), PictureError> {
        let is_change = first == 0;
        let mut position = first;
        loop {
            let (zeros, value) = match bits.read_code(&codes.coefficients)? {
                // The shortest code ends the block, unless it is the first one or a longer one.
                Coefficient::Known { zeros: 0, size: 1 } if position > 0 && !bits.read_flag() => {
                    return Ok(());
                }
                Coefficient::Known { zeros, size } => {
                    let size = i32::from(size);
                    (usize::from(zeros), if bits.read_flag() { -size } else { size })
                }
                Coefficient::Written => {
                    let zeros = bits.read(ZEROS_BITS) as usize;
                    (zeros, written(bits))
                }
            };
            position += zeros;
            let place = ZIGZAG.get(position).ok_or(PictureError::TooManyCoefficients)?;
            let place = usize::from(*place);
            let factor = quantiser.scale * i32::from(quantiser.matrix[place]);
            let half = if is_change { value.signum() } else { 0 };
            let coefficient = (2 * value + half) * factor / QUANTISER_DIVISOR;
            // An even coefficient goes one step towards zero.
            let is_even = coefficient % 2 == 0;
            let coefficient = coefficient - if is_even { coefficient.signum() } else { 0 };
            self.frequencies[place] = coefficient.clamp(LOWEST_COEFFICIENT, HIGHEST_COEFFICIENT);
            self.is_flat &= place == 0;
            position += 1;
        }
    }

    /// Replaces a square of a plane.
    pub(in crate::video) fn replace(
        &self,
        plane: &mut Plane,
        corner: [usize; 2],
    ) -> Result<(), PictureError> {
        self.write(plane, corner, |_, value| value)
    }

    /// Changes a square of a plane.
    pub(in crate::video) fn change(&self, plane: &mut Plane, corner: [usize; 2]) -> Result<(), PictureError> {
        self.write(plane, corner, |pixel, value| i32::from(pixel) + value)
    }

    fn write(
        &self,
        plane: &mut Plane,
        [left, top]: [usize; 2],
        combined: impl Fn(u8, i32) -> i32,
    ) -> Result<(), PictureError> {
        let square = Square {
            corner: [left, top],
            length: SIDE,
        };
        if !plane.contains(square) {
            return Err(PictureError::BlockOutside);
        }
        let values = if self.is_flat {
            let average = self.frequencies[0] + AVERAGE_DIVISOR / 2;
            [average.div_euclid(AVERAGE_DIVISOR); BLOCK_LENGTH]
        } else {
            inverse_transform(&self.frequencies)
        };
        for (row, values) in values.as_chunks::<SIDE>().0.iter().enumerate() {
            for (pixel, value) in plane.line_mut([left, top + row], SIDE).iter_mut().zip(values) {
                *pixel = combined(*pixel, *value).clamp(0, u8::MAX.into()) as u8;
            }
        }
        Ok(())
    }
}

/// A coefficient that has no code of its own.
fn written(bits: &mut BitReader) -> i32 {
    let mut read = || bits.read(SHORT_BITS) as i32;
    match read() {
        LONG_POSITIVE => read(),
        LONG_NEGATIVE => read() - SHORT_RANGE,
        value if value > LONG_NEGATIVE => value - SHORT_RANGE,
        value => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUANTISER: Quantiser = Quantiser {
        scale: 4,
        matrix: &[16; BLOCK_LENGTH],
    };

    fn bytes(bits: &str) -> Vec<u8> {
        let mut bits = bits.replace(' ', "");
        while !bits.len().is_multiple_of(8) {
            bits.push('0');
        }
        let bytes = bits.as_bytes().chunks(8);
        let byte = |bits: &[u8]| bits.iter().fold(0, |byte, bit| byte << 1 | (bit - b'0'));
        bytes.map(byte).collect()
    }

    #[test]
    fn a_change_starts_with_its_shortest_code() {
        // 1, then -1 after a zero, then 200 written after its code, then the end.
        let bytes = bytes("10 0111 000001 000010 00000000 11001000 10");
        let codes = PictureCodes::new();
        let mut bits = BitReader::new(&bytes);
        let block = Block::read_change(&mut bits, &codes, QUANTISER).expect("a block");
        assert!(!block.is_flat);
        let known: Vec<_> = block
            .frequencies
            .iter()
            .enumerate()
            .filter(|(_, value)| **value != 0)
            .collect();
        assert_eq!(known, [(0, &11), (2, &1603), (8, &-11)]);
        assert!(!bits.is_past_end());
    }

    #[test]
    fn a_whole_block_ends_with_the_shortest_code() {
        let bytes = bytes("111 10");
        let codes = PictureCodes::new();
        let block = Block::read_whole(&mut BitReader::new(&bytes), &codes, QUANTISER, 804).expect("a block");
        assert_eq!(block.frequencies[..2], [804, -7]);
    }

    #[test]
    fn a_flat_block_keeps_to_the_possible_pixels() {
        let mut plane = Plane {
            width: 8,
            height: 8,
            values: vec![200; 64],
        };
        let mut block = Block::empty();
        block.frequencies[0] = -804;
        block.change(&mut plane, [0, 0]).expect("a square in the plane");
        assert_eq!(plane.values, [100; 64]);
        block.replace(&mut plane, [0, 0]).expect("a square in the plane");
        assert_eq!(plane.values, [0; 64]);
        assert_eq!(block.replace(&mut plane, [1, 0]), Err(PictureError::BlockOutside));
    }
}
