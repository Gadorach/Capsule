use thiserror::Error;

use super::Address;
use crate::bytes::OutOfBounds;
use crate::image::DiscImageError;

/// Why the executable's data could not be read.
#[derive(Debug, Error)]
pub enum DolExecutableError {
    /// The disc image could not be read.
    #[error("cannot read the executable")]
    Image(#[from] DiscImageError),
    /// The executable's header is damaged.
    #[error("the executable's header is damaged")]
    DamagedHeader(#[source] OutOfBounds),
    /// The executable does not match the tables of the selected release.
    #[error("the executable does not match the supported retail release")]
    UnexpectedExecutable,
    /// No section covers the address.
    #[error("{length} bytes at {address} are not part of the executable")]
    Unmapped {
        /// Address that was requested.
        address: Address,
        /// Number of bytes requested.
        length: usize,
    },
}
