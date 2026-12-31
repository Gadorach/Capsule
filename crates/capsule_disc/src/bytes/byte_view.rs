use super::OutOfBounds;

/// Borrowed game data with checked reads.
///
/// Values are big-endian unless the method says otherwise, which is the console's native order.
#[derive(Debug, Clone, Copy)]
pub struct ByteView<'a> {
    data: &'a [u8],
}

impl<'a> ByteView<'a> {
    /// Wraps `data`.
    #[must_use]
    pub const fn new(data: &'a [u8]) -> Self {
        Self { data }
    }

    /// The wrapped bytes.
    #[must_use]
    pub const fn data(&self) -> &'a [u8] {
        self.data
    }

    /// Number of bytes available.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether there is nothing to read.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Returns `length` bytes starting at `offset`.
    ///
    /// # Errors
    /// Fails when the range does not fit in the data.
    pub fn slice(&self, offset: usize, length: usize) -> Result<&'a [u8], OutOfBounds> {
        offset
            .checked_add(length)
            .and_then(|end| self.data.get(offset..end))
            .ok_or(OutOfBounds {
                offset,
                length,
                available: self.data.len(),
            })
    }

    /// The data from `offset` to the end.
    ///
    /// # Errors
    /// Fails when the offset is after the end of the data.
    pub fn tail(&self, offset: usize) -> Result<Self, OutOfBounds> {
        self.slice(offset, self.data.len().saturating_sub(offset))
            .map(Self::new)
    }

    fn array<const LENGTH: usize>(&self, offset: usize) -> Result<[u8; LENGTH], OutOfBounds> {
        let mut bytes = [0; LENGTH];
        bytes.copy_from_slice(self.slice(offset, LENGTH)?);
        Ok(bytes)
    }

    /// Reads an unsigned byte.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u8(&self, offset: usize) -> Result<u8, OutOfBounds> {
        Ok(u8::from_be_bytes(self.array(offset)?))
    }

    /// Reads a signed byte.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn i8(&self, offset: usize) -> Result<i8, OutOfBounds> {
        Ok(i8::from_be_bytes(self.array(offset)?))
    }

    /// Reads an unsigned halfword.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u16(&self, offset: usize) -> Result<u16, OutOfBounds> {
        Ok(u16::from_be_bytes(self.array(offset)?))
    }

    /// Reads a signed halfword.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn i16(&self, offset: usize) -> Result<i16, OutOfBounds> {
        Ok(i16::from_be_bytes(self.array(offset)?))
    }

    /// Reads an unsigned word.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u32(&self, offset: usize) -> Result<u32, OutOfBounds> {
        Ok(u32::from_be_bytes(self.array(offset)?))
    }

    /// Reads a signed word.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn i32(&self, offset: usize) -> Result<i32, OutOfBounds> {
        Ok(i32::from_be_bytes(self.array(offset)?))
    }

    /// Reads a single-precision float.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn f32(&self, offset: usize) -> Result<f32, OutOfBounds> {
        Ok(f32::from_be_bytes(self.array(offset)?))
    }

    /// Reads three consecutive floats.
    ///
    /// # Errors
    /// Fails when any of them is outside the data.
    pub fn vector3(&self, offset: usize) -> Result<[f32; 3], OutOfBounds> {
        let component = size_of::<f32>();
        Ok([
            self.f32(offset)?,
            self.f32(offset + component)?,
            self.f32(offset + 2 * component)?,
        ])
    }

    /// Reads an unsigned double word.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u64(&self, offset: usize) -> Result<u64, OutOfBounds> {
        Ok(u64::from_be_bytes(self.array(offset)?))
    }

    /// Reads an unsigned little-endian double word.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u64_little_endian(&self, offset: usize) -> Result<u64, OutOfBounds> {
        Ok(u64::from_le_bytes(self.array(offset)?))
    }

    /// Reads an unsigned little-endian word.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn u32_little_endian(&self, offset: usize) -> Result<u32, OutOfBounds> {
        Ok(u32::from_le_bytes(self.array(offset)?))
    }

    /// Reads a word used as an offset or a size.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn size(&self, offset: usize) -> Result<usize, OutOfBounds> {
        // A 32-bit value always fits in the pointer size of the supported targets.
        Ok(self.u32(offset)? as usize)
    }

    /// Reads the bytes of a zero-terminated string, stopping at the end of the data if there is no terminator.
    ///
    /// # Errors
    /// Fails when the offset is outside the data.
    pub fn terminated(&self, offset: usize) -> Result<&'a [u8], OutOfBounds> {
        let tail = self.data.get(offset..).ok_or(OutOfBounds {
            offset,
            length: 1,
            available: self.data.len(),
        })?;
        let end = tail.iter().position(|&byte| byte == 0).unwrap_or(tail.len());
        Ok(&tail[..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_are_big_endian() {
        let view = ByteView::new(&[0x3f, 0x80, 0x00, 0x00, 0xff, 0xfe]);
        assert_eq!(view.f32(0), Ok(1.0));
        assert_eq!(view.i16(4), Ok(-2));
        assert_eq!(view.u32_little_endian(0), Ok(0x803f));
    }

    #[test]
    fn a_read_past_the_end_is_an_error() {
        let view = ByteView::new(&[0; 6]);
        assert_eq!(
            view.u32(4),
            Err(OutOfBounds {
                offset: 4,
                length: 4,
                available: 6
            })
        );
        assert!(view.slice(usize::MAX, 2).is_err());
    }

    #[test]
    fn a_string_stops_at_its_terminator() {
        let view = ByteView::new(b"borg\0rest");
        assert_eq!(view.terminated(0), Ok(b"borg".as_slice()));
        assert_eq!(view.terminated(5), Ok(b"rest".as_slice()));
    }
}
