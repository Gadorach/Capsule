use crate::picture::PictureRate;
use crate::video::PictureError;
use crate::video::bits::BitReader;

/// Number of pixels, and of coefficients, in a block of eight by eight.
pub(in crate::video) const BLOCK_LENGTH: usize = 64;

/// What each coefficient of a block is multiplied by, row after row.
pub(in crate::video) type QuantiserMatrix = [u8; BLOCK_LENGTH];

/// Place of each coefficient, in the order they are written.
pub(in crate::video) const ZIGZAG: [u8; BLOCK_LENGTH] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7,
    14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39,
    46, 53, 60, 61, 54, 47, 55, 62, 63,
];

/// Matrix of the blocks that are made of nothing else, when the stream has none.
const INTRA_MATRIX: QuantiserMatrix = [
    8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38, 22, 22,
    26, 27, 29, 34, 37, 40, 22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58, 26, 27, 29, 34,
    38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83,
];
/// Matrix of the other blocks, when the stream has none.
const CHANGE_MATRIX: QuantiserMatrix = [16; BLOCK_LENGTH];

const SIZE_BITS: u32 = 12;
const SHAPE_BITS: u32 = 4;
const RATE_BITS: u32 = 4;
/// Bits of the number of bits in a second, of a mark, of the size of the buffer and of its limits.
const FLOW_BITS: u32 = 18 + 1 + 10 + 1;
const FACTOR_BITS: u32 = 8;

/// Pictures and seconds of each rate a stream can name, the first number being 1.
const RATES: [[u32; 2]; 8] = [
    [24_000, 1001],
    [24, 1],
    [25, 1],
    [30_000, 1001],
    [30, 1],
    [50, 1],
    [60_000, 1001],
    [60, 1],
];

/// What a stream says before its pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::video) struct SequenceHeader {
    /// Width and height, in pixels.
    pub(in crate::video) size: [usize; 2],
    pub(in crate::video) rate: PictureRate,
    /// For the blocks that are made of nothing else.
    pub(in crate::video) intra_matrix: QuantiserMatrix,
    /// For those that change what comes from another picture.
    pub(in crate::video) change_matrix: QuantiserMatrix,
}

impl SequenceHeader {
    pub(in crate::video) fn read(content: &[u8]) -> Result<Self, PictureError> {
        let mut bits = BitReader::new(content);
        let size = [bits.read(SIZE_BITS), bits.read(SIZE_BITS)].map(|length| length as usize);
        if size.contains(&0) {
            return Err(PictureError::EmptySize);
        }
        bits.skip(SHAPE_BITS);
        let code = bits.read(RATE_BITS);
        let rate = code.checked_sub(1).and_then(|index| RATES.get(index as usize));
        let [pictures, seconds] = *rate.ok_or(PictureError::UnknownRate { code })?;
        bits.skip(FLOW_BITS);
        let header = Self {
            size,
            rate: PictureRate { pictures, seconds },
            intra_matrix: read_matrix(&mut bits).unwrap_or(INTRA_MATRIX),
            change_matrix: read_matrix(&mut bits).unwrap_or(CHANGE_MATRIX),
        };
        if bits.is_past_end() {
            return Err(PictureError::Truncated);
        }
        Ok(header)
    }
}

/// The matrix the stream has, if any.
fn read_matrix(bits: &mut BitReader) -> Option<QuantiserMatrix> {
    bits.read_flag().then(|| {
        let mut matrix = [0; BLOCK_LENGTH];
        for place in ZIGZAG {
            matrix[usize::from(place)] = bits.read(FACTOR_BITS) as u8;
        }
        matrix
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_tells_its_size_its_rate_and_its_matrices() {
        let mut content = vec![0x28, 0x01, 0xc0, 0xc4, 0xff, 0xff, 0xe7, 0b10];
        // The factors of the first matrix start at the last bit of a byte, and no second matrix follows them.
        content.extend([2 << 1; BLOCK_LENGTH]);
        let header = SequenceHeader::read(&content).expect("a header");
        assert_eq!(header.size, [640, 448]);
        let rate = PictureRate {
            pictures: 30_000,
            seconds: 1001,
        };
        assert_eq!(header.rate, rate);
        assert_eq!(header.intra_matrix, [2; BLOCK_LENGTH]);
        assert_eq!(header.change_matrix, CHANGE_MATRIX);
        assert_eq!(SequenceHeader::read(&content[..20]), Err(PictureError::Truncated));
        content[3] = 0xc0;
        let refusal = SequenceHeader::read(&content);
        assert_eq!(refusal, Err(PictureError::UnknownRate { code: 0 }));
    }
}
