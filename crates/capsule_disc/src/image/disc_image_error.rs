use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::bytes::OutOfBounds;

/// Why a disc image could not be used.
#[derive(Debug, Error)]
pub enum DiscImageError {
    /// The image could not be opened.
    #[error("cannot open the disc image {}", path.display())]
    Open {
        /// Path of the image.
        path: PathBuf,
        /// Cause reported by the system.
        #[source]
        source: io::Error,
    },
    /// The image could not be read.
    #[error("cannot read {size:#x} bytes at {offset:#x} in the disc image")]
    Read {
        /// Position of the read.
        offset: u64,
        /// Size of the read.
        size: u64,
        /// Cause reported by the system.
        #[source]
        source: io::Error,
    },
    /// The file does not carry the marker every GameCube disc starts with.
    #[error("{} is not a GameCube disc image", path.display())]
    NotAGameCubeDisc {
        /// Path of the image.
        path: PathBuf,
    },
    /// The image is stored in a way that cannot be read.
    #[error("disc images in the {format} format cannot be read")]
    UnsupportedFormat {
        /// Name of the format.
        format: &'static str,
    },
    /// A part of a compressed image does not have what it should.
    #[error("the block {block} of the disc image is damaged")]
    DamagedBlock {
        /// Number of the block.
        block: usize,
    },
    /// The end of the file of a compressed image is missing.
    #[error("the disc image has {size:#x} bytes instead of {expected:#x}")]
    Truncated {
        /// Size of the file.
        size: u64,
        /// Size it should have.
        expected: u64,
    },
    /// A file of the disc goes further than the end of the image.
    #[error("the disc image stops at {size:#x}, before the end of {name}")]
    IncompleteFile {
        /// Name of the file.
        name: String,
        /// Size of the content of the image.
        size: u64,
    },
    /// The file table points outside itself.
    #[error("the disc's file table is damaged")]
    DamagedFileTable(#[from] OutOfBounds),
    /// The disc has no file with that name.
    #[error("the disc has no file named {name}")]
    MissingFile {
        /// Name that was requested.
        name: String,
    },
}
