use thiserror::Error;

use super::CompressionError;
use crate::bytes::OutOfBounds;

/// Why a container could not be used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PzzContainerError {
    /// The container's table does not describe the data that follows it.
    #[error("the container's table does not match its {available:#x} bytes")]
    NotAContainer {
        /// Size of the container.
        available: usize,
    },
    /// A file of the container lies outside it.
    #[error("file {index} of the container is outside it")]
    FileOutOfBounds {
        /// Position of the file in the container.
        index: usize,
        /// Position of the invalid read.
        #[source]
        source: OutOfBounds,
    },
    /// A compressed file could not be expanded.
    #[error("file {index} of the container cannot be expanded")]
    Compression {
        /// Position of the file in the container.
        index: usize,
        /// Cause reported by the decoder.
        #[source]
        source: CompressionError,
    },
    /// The container has no file at that position.
    #[error("the container has no file {index}")]
    MissingFile {
        /// Position that was requested.
        index: usize,
    },
}
