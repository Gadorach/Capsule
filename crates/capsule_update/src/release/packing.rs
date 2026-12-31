use miniz_oxide::deflate::{CompressionLevel, compress_to_vec_zlib};
use miniz_oxide::inflate::decompress_to_vec_zlib_with_limit;

/// Some bytes cannot be unpacked, or take more room than they should.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("what is packed is damaged")]
pub struct PackingError;

/// Makes some bytes shorter to send them.
#[must_use]
pub fn pack(bytes: &[u8]) -> Vec<u8> {
    compress_to_vec_zlib(bytes, CompressionLevel::DefaultLevel as u8)
}

/// The bytes that have been packed, which are at most some number of them.
///
/// # Errors
/// Fails when they are damaged or too many.
pub fn unpack(packed: &[u8], most: u64) -> Result<Vec<u8>, PackingError> {
    let most = usize::try_from(most).unwrap_or(usize::MAX);
    decompress_to_vec_zlib_with_limit(packed, most).map_err(|_| PackingError)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back_as_they_are() {
        let bytes = b"Gotcha".repeat(100);
        let packed = pack(&bytes);
        assert!(packed.len() < bytes.len());
        assert_eq!(unpack(&packed, 600), Ok(bytes));
        assert_eq!(unpack(&packed, 599), Err(PackingError));
        assert_eq!(unpack(&packed[..packed.len() / 2], 600), Err(PackingError));
        assert_eq!(unpack(&pack(b""), 0), Ok(Vec::new()));
    }
}
