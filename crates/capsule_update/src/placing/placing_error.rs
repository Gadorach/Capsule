use std::io;
use std::path::PathBuf;

use crate::release::ReleaseError;

/// A copy of the game cannot be changed, and is as it was.
#[derive(Debug, thiserror::Error)]
pub enum PlacingError {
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
    /// A file cannot be moved.
    #[error("cannot move {} to {}", from.display(), to.display())]
    Unmovable {
        /// Where it is.
        from: PathBuf,
        /// Where it goes.
        to: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A file that has been downloaded is not there any more.
    #[error("{} is gone", path.display())]
    Gone {
        /// The file.
        path: PathBuf,
    },
    /// Something is where a file of the former release has to go.
    #[error("{} cannot be removed", path.display())]
    Occupied {
        /// What is there.
        path: PathBuf,
    },
    /// The list of a release is not valid.
    #[error("{} is not the list of a release", path.display())]
    Release {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: ReleaseError,
    },
    /// What is being placed is not known.
    #[error("{} does not tell what is being placed", path.display())]
    Plan {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// What is about to be placed cannot be written.
    #[error("what is about to be placed cannot be written")]
    PlanUnwritable(#[from] toml::ser::Error),
    /// Another game of the same folder is being updated.
    #[error("another game is updating {}", folder.display())]
    Busy {
        /// The folder.
        folder: PathBuf,
    },
}

/// What is told of a file that cannot be read.
pub(super) fn unreadable(path: PathBuf) -> impl FnOnce(io::Error) -> PlacingError {
    |source| PlacingError::Unreadable { path, source }
}

/// What is told of a file that cannot be written.
pub(super) fn unwritable(path: PathBuf) -> impl FnOnce(io::Error) -> PlacingError {
    |source| PlacingError::Unwritable { path, source }
}
