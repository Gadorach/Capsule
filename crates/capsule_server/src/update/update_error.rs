use std::io;
use std::path::PathBuf;

use capsule_update::release::{ReleaseError, ReleaseFolderError};
use iroh::endpoint::WriteError;

/// A release cannot be given.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The releases cannot be read.
    #[error("the releases cannot be read")]
    Folder(#[from] ReleaseFolderError),
    /// The list of a release cannot be sent.
    #[error("the list of a release cannot be sent")]
    List(#[from] ReleaseError),
    /// A file of a release is not there, or is damaged.
    #[error("{}, which is `{name}`, is not whole", path.display())]
    Missing {
        /// Its path in the game.
        name: String,
        /// Where it should be.
        path: PathBuf,
    },
    /// A file cannot be read any more.
    #[error("a file of a release cannot be read")]
    File(#[from] io::Error),
    /// The copy asks for something that no release has.
    #[error("somebody asks for what no release has")]
    Refused,
    /// The copy does not listen any more.
    #[error("somebody does not take what they have asked for")]
    Slow,
    /// The copy has gone.
    #[error("somebody has gone")]
    Gone(#[from] WriteError),
}
