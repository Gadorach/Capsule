use crate::video::PictureError;
use crate::video::bits::BitReader;

const ORDER_BITS: u32 = 10;
const KIND_BITS: u32 = 3;
const DELAY_BITS: u32 = 16;
const VECTOR_SIZE_BITS: u32 = 3;

/// What a picture is made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::video) enum PictureKind {
    /// Nothing else.
    Intra,
    /// The picture before it.
    Predicted,
    /// The pictures before and after it.
    Bidirectional,
}

/// How the vectors of a picture are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::video) struct VectorFormat {
    /// Bits that follow the code of a change.
    pub(in crate::video) extra_bits: u32,
    /// Whether they are in pixels instead of halves of pixels.
    pub(in crate::video) is_whole: bool,
}

impl VectorFormat {
    fn read(bits: &mut BitReader) -> Result<Self, PictureError> {
        let is_whole = bits.read_flag();
        let size = bits.read(VECTOR_SIZE_BITS);
        let extra_bits = size.checked_sub(1).ok_or(PictureError::MissingVectorSize)?;
        Ok(Self { extra_bits, is_whole })
    }
}

/// What a picture says before its slices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::video) struct PictureHeader {
    pub(in crate::video) kind: PictureKind,
    /// Vectors to the picture before.
    pub(in crate::video) forward: VectorFormat,
    /// Vectors to the picture after.
    pub(in crate::video) backward: VectorFormat,
}

impl PictureHeader {
    pub(in crate::video) fn read(content: &[u8]) -> Result<Self, PictureError> {
        let mut bits = BitReader::new(content);
        bits.skip(ORDER_BITS);
        let kind = match bits.read(KIND_BITS) {
            1 => PictureKind::Intra,
            2 => PictureKind::Predicted,
            3 => PictureKind::Bidirectional,
            kind => return Err(PictureError::UnsupportedKind { kind }),
        };
        bits.skip(DELAY_BITS);
        let forward = match kind {
            PictureKind::Intra => VectorFormat::default(),
            PictureKind::Predicted | PictureKind::Bidirectional => VectorFormat::read(&mut bits)?,
        };
        let backward = match kind {
            PictureKind::Intra | PictureKind::Predicted => VectorFormat::default(),
            PictureKind::Bidirectional => VectorFormat::read(&mut bits)?,
        };
        if bits.is_past_end() {
            return Err(PictureError::Truncated);
        }
        Ok(Self {
            kind,
            forward,
            backward,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_says_what_it_comes_from() {
        // Order 5, bidirectional, delay 0xffff, whole vectors of size 2, then half ones of size 3.
        let bits = 0b0000_0001_0101_1111_1111_1111_1111_1101_0001_1000_u64;
        let content = &bits.to_be_bytes()[3..];
        let header = PictureHeader::read(content).expect("a header");
        assert_eq!(header.kind, PictureKind::Bidirectional);
        assert_eq!((header.forward.extra_bits, header.forward.is_whole), (1, true));
        assert_eq!((header.backward.extra_bits, header.backward.is_whole), (2, false));
        assert_eq!(PictureHeader::read(&[0, 0x08]), Err(PictureError::Truncated));
        assert_eq!(
            PictureHeader::read(&[0, 0x20, 0, 0]),
            Err(PictureError::UnsupportedKind { kind: 4 })
        );
    }
}
