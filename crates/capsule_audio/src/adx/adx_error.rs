use capsule_disc::bytes::OutOfBounds;
use thiserror::Error;

/// Why an ADX file cannot be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AdxError {
    /// The file does not start with the mark of the format.
    #[error("the file starts with {mark:#06x} instead of the mark of ADX")]
    NotAdx {
        /// What it starts with.
        mark: u16,
    },
    /// The file is too short.
    #[error("the file is too short")]
    Truncated(#[from] OutOfBounds),
    /// The samples are not written the usual way.
    #[error("the encoding {encoding} with blocks of {block_size} bytes and {bits} bits is not supported")]
    UnsupportedEncoding {
        /// Number of the encoding.
        encoding: u8,
        /// Size of a block, in bytes.
        block_size: u8,
        /// Size of a sample, in bits.
        bits: u8,
    },
    /// The file has neither one nor two channels.
    #[error("{count} channels are not supported")]
    UnsupportedChannels {
        /// Number of channels.
        count: u8,
    },
    /// The file has no frame in a second.
    #[error("the file has no rate")]
    MissingRate,
}
