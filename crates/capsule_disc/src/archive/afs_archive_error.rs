use thiserror::Error;

use crate::bytes::OutOfBounds;
use crate::image::DiscImageError;

/// Why an archive could not be used.
#[derive(Debug, Error)]
pub enum AfsArchiveError {
    /// The disc image could not be read.
    #[error("cannot read the archive {name}")]
    Image {
        /// Name of the archive.
        name: String,
        /// Cause reported by the disc image.
        #[source]
        source: DiscImageError,
    },
    /// The file does not start with the archive marker.
    #[error("{name} is not an AFS archive")]
    NotAnArchive {
        /// Name of the file.
        name: String,
    },
    /// The archive's own tables point outside it.
    #[error("the tables of the archive {name} are damaged")]
    DamagedTable {
        /// Name of the archive.
        name: String,
        /// Position of the invalid read.
        #[source]
        source: OutOfBounds,
    },
}
