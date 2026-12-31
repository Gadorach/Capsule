use std::io;
use std::path::PathBuf;

use super::{ReleaseError, VersionNumber};

/// The folder of the releases cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseFolderError {
    /// A folder cannot be read.
    #[error("cannot read the folder {}", path.display())]
    Folder {
        /// The folder.
        path: PathBuf,
        /// Why.
        #[source]
        source: walkdir::Error,
    },
    /// A file cannot be read.
    #[error("cannot read {}", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A file cannot be written.
    #[error("cannot write {}", path.display())]
    Unwritable {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A file that is of no use any more cannot be removed.
    #[error("cannot remove {}", path.display())]
    Unremovable {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The name of a file cannot be written in a list.
    #[error("the name of {} is not made of characters", path.display())]
    Name {
        /// The file.
        path: PathBuf,
    },
    /// The list of a release is not valid.
    #[error("{} is not the list of a release", path.display())]
    Release {
        /// The file, or the folder of the game when the release is made.
        path: PathBuf,
        /// Why.
        #[source]
        source: ReleaseError,
    },
    /// Nobody would take a release that is not after the last one.
    #[error("the release {number} is not after the release {last}")]
    NotNewer {
        /// Its number.
        number: VersionNumber,
        /// The number of the last one.
        last: VersionNumber,
    },
}
