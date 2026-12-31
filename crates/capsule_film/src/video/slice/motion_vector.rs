use crate::video::PictureError;
use crate::video::bits::BitReader;
use crate::video::codes::PictureCodes;
use crate::video::header::VectorFormat;

/// Steps between the shortest vector and the longest one, before what the size of the vectors adds.
const RANGE: i32 = 32;

/// How far a macroblock is from the place it comes from, in halves of pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct MotionVector {
    pub(super) x: i32,
    pub(super) y: i32,
}

impl MotionVector {
    /// The same way in the planes of the colours.
    pub(super) const fn for_colours(self) -> Self {
        Self {
            x: self.x / 2,
            y: self.y / 2,
        }
    }
}

/// The vectors to one of the other pictures, each one being written as a change of the last one.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct VectorTrack {
    format: VectorFormat,
    /// The last vector, as it is written.
    last: MotionVector,
}

impl VectorTrack {
    pub(super) const fn new(format: VectorFormat) -> Self {
        Self {
            format,
            last: MotionVector { x: 0, y: 0 },
        }
    }

    /// Starts again from no movement.
    pub(super) const fn reset(&mut self) {
        self.last = MotionVector { x: 0, y: 0 };
    }

    /// The last vector.
    pub(super) const fn vector(&self) -> MotionVector {
        let unit = if self.format.is_whole { 2 } else { 1 };
        MotionVector {
            x: self.last.x * unit,
            y: self.last.y * unit,
        }
    }

    /// Goes to the next vector.
    pub(super) fn read(&mut self, bits: &mut BitReader, codes: &PictureCodes) -> Result<(), PictureError> {
        self.last = MotionVector {
            x: self.read_length(bits, codes, self.last.x)?,
            y: self.read_length(bits, codes, self.last.y)?,
        };
        Ok(())
    }

    fn read_length(
        &self,
        bits: &mut BitReader,
        codes: &PictureCodes,
        last: i32,
    ) -> Result<i32, PictureError> {
        let extra_bits = self.format.extra_bits;
        let code = i32::from(bits.read_code(&codes.motions)?);
        let change = if code == 0 || extra_bits == 0 {
            code
        } else {
            let size = ((code.abs() - 1) << extra_bits) + bits.read(extra_bits) as i32 + 1;
            size * code.signum()
        };
        // A vector that would be too long comes back from the other side.
        let range = RANGE << extra_bits;
        Ok((last + change + range / 2).rem_euclid(range) - range / 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vector_changes_the_last_one_and_comes_back_from_the_other_side() {
        let codes = PictureCodes::new();
        let mut track = VectorTrack::new(VectorFormat {
            extra_bits: 1,
            is_whole: true,
        });
        // 16 with a bit, thus 32, then nothing: the longest vector is 31.
        let bytes = [0b0000_0011, 0b0001_1000];
        track.read(&mut BitReader::new(&bytes), &codes).expect("a vector");
        assert_eq!(track.vector(), MotionVector { x: -64, y: 0 });
        // -1 with no bit, then 2 with one.
        let bytes = [0b0110_0010, 0b1000_0000];
        track.read(&mut BitReader::new(&bytes), &codes).expect("a vector");
        assert_eq!(track.vector(), MotionVector { x: 62, y: 8 });
        assert_eq!(track.vector().for_colours(), MotionVector { x: 31, y: 4 });
        track.reset();
        assert_eq!(track.vector(), MotionVector::default());
    }
}
