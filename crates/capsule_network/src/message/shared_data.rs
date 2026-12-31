use std::fmt;

use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;
use serde::{Deserialize, Serialize};

/// What a computer gives to the others before they play together, which only the game reads.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<u8>", into = "Vec<u8>")]
pub struct SharedData(Vec<u8>);

/// Something cannot be given to the other computers, or cannot be read from them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SharedDataError {
    /// It takes too much room.
    #[error("the shared data takes {length} bytes, and at most {longest} are allowed")]
    TooLong {
        /// Its number of bytes.
        length: usize,
        /// The most that are allowed.
        longest: usize,
    },
    /// It cannot be unpacked, or takes too much room once it is.
    #[error("the shared data cannot be unpacked")]
    Unreadable,
}

impl SharedData {
    /// Most bytes that go from one computer to another.
    pub const LONGEST_PACKED: usize = 512 * 1024;
    /// Most bytes once they are unpacked.
    pub const LONGEST: usize = 16 * 1024 * 1024;

    /// Packs some bytes.
    ///
    /// # Errors
    /// Fails when there are too many of them.
    pub fn pack(bytes: &[u8]) -> Result<Self, SharedDataError> {
        check(bytes.len(), Self::LONGEST)?;
        compress_to_vec_zlib(bytes, CompressionLevel::DefaultCompression as u8).try_into()
    }

    /// The bytes that were packed.
    ///
    /// # Errors
    /// Fails when they are not packed as they should be, or when there are too many of them.
    pub fn unpack(&self) -> Result<Vec<u8>, SharedDataError> {
        decompress_to_vec_zlib_with_limit(&self.0, Self::LONGEST).map_err(|_| SharedDataError::Unreadable)
    }
}

impl Default for SharedData {
    /// Nothing at all.
    fn default() -> Self {
        Self(compress_to_vec_zlib(
            &[],
            CompressionLevel::DefaultCompression as u8,
        ))
    }
}

impl TryFrom<Vec<u8>> for SharedData {
    type Error = SharedDataError;

    fn try_from(packed: Vec<u8>) -> Result<Self, Self::Error> {
        check(packed.len(), Self::LONGEST_PACKED)?;
        Ok(Self(packed))
    }
}

impl From<SharedData> for Vec<u8> {
    fn from(data: SharedData) -> Self {
        data.0
    }
}

impl fmt::Debug for SharedData {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "SharedData({} bytes)", self.0.len())
    }
}

const fn check(length: usize, longest: usize) -> Result<(), SharedDataError> {
    if length > longest {
        return Err(SharedDataError::TooLong { length, longest });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_back() {
        let bytes = b"a campaign, a campaign, a campaign".repeat(100);
        let data = SharedData::pack(&bytes).expect("some data");
        assert!(data.0.len() < bytes.len());
        assert_eq!(data.unpack(), Ok(bytes));
        assert_eq!(SharedData::default().unpack(), Ok(Vec::new()));
    }

    #[test]
    fn what_unpacks_to_too_much_is_refused() {
        let bytes = vec![0; SharedData::LONGEST + 1];
        assert!(matches!(
            SharedData::pack(&bytes),
            Err(SharedDataError::TooLong { .. })
        ));
        let packed = compress_to_vec_zlib(&bytes, 6);
        let data = SharedData::try_from(packed).expect("a few bytes");
        assert_eq!(data.unpack(), Err(SharedDataError::Unreadable));
        assert!(SharedData::try_from(vec![0; SharedData::LONGEST_PACKED + 1]).is_err());
        let noise = SharedData::try_from(vec![1, 2, 3]).expect("a few bytes");
        assert_eq!(noise.unpack(), Err(SharedDataError::Unreadable));
    }
}
