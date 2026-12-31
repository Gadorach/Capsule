use super::CodeTable;
use crate::video::PictureError;

const WINDOW_SIZE: usize = size_of::<u64>();
/// Largest number of bits that can be read at once, whatever the place in the first byte.
const LONGEST: u32 = u64::BITS - u8::BITS;

/// Reads bits one after the other, zeros coming after the last one.
#[derive(Debug, Clone)]
pub(in crate::video) struct BitReader<'a> {
    bytes: &'a [u8],
    /// Number of bits already read.
    position: usize,
}

impl<'a> BitReader<'a> {
    pub(in crate::video) const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }

    /// The next bits, which stay to be read.
    pub(in crate::video) fn peek(&self, count: u32) -> u32 {
        debug_assert!((1..=LONGEST.min(u32::BITS)).contains(&count));
        let start = self.position / u8::BITS as usize;
        let window = match self.bytes.get(start..start + WINDOW_SIZE) {
            Some(window) => <[u8; WINDOW_SIZE]>::try_from(window).unwrap_or_default(),
            None => {
                let rest = self.bytes.get(start..).unwrap_or_default();
                std::array::from_fn(|index| rest.get(index).copied().unwrap_or_default())
            }
        };
        let window = u64::from_be_bytes(window) << (self.position % u8::BITS as usize);
        (window >> (u64::BITS - count)) as u32
    }

    pub(in crate::video) const fn skip(&mut self, count: u32) {
        self.position += count as usize;
    }

    pub(in crate::video) fn read(&mut self, count: u32) -> u32 {
        let bits = self.peek(count);
        self.skip(count);
        bits
    }

    pub(in crate::video) fn read_flag(&mut self) -> bool {
        self.read(1) == 1
    }

    /// Reads one of the codes of a table.
    pub(in crate::video) fn read_code<T: Copy>(&mut self, table: &CodeTable<T>) -> Result<T, PictureError> {
        let bits = self.peek(CodeTable::<T>::LONGEST);
        let (value, length) = table.find(bits).ok_or(PictureError::UnknownCode)?;
        self.skip(length);
        Ok(value)
    }

    /// Whether more bits than there were have been read.
    pub(in crate::video) const fn is_past_end(&self) -> bool {
        self.position > self.bytes.len() * u8::BITS as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_read_from_the_highest_one() {
        let bytes = [0b1010_0110, 0xff, 0, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc];
        let mut bits = BitReader::new(&bytes);
        assert_eq!((bits.read(3), bits.read(2), bits.peek(3)), (5, 0, 6));
        assert_eq!(bits.read(11), 0b110_1111_1111);
        assert_eq!(bits.read(8), 0);
        assert_eq!(bits.read(32), 0x1234_5678);
        assert_eq!(bits.read(12), 0x9ab);
        assert!(!bits.is_past_end());
        assert_eq!((bits.read(4), bits.is_past_end()), (0xc, false));
        assert_eq!((bits.read(5), bits.is_past_end()), (0, true));
    }
}
