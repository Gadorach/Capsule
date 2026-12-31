use thiserror::Error;

/// A read that falls outside the data it was aimed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("read of {length} bytes at {offset:#x} is outside the {available:#x} bytes available")]
pub struct OutOfBounds {
    /// Offset of the first byte requested.
    pub offset: usize,
    /// Number of bytes requested.
    pub length: usize,
    /// Size of the data being read.
    pub available: usize,
}
