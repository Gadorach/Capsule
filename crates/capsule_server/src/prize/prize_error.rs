use std::io;
use std::path::PathBuf;

use capsule_network::service::PrizeFilesError;

/// Something that a tournament gives cannot be sent.
#[derive(Debug, thiserror::Error)]
pub enum PrizeError {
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
    File {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A folder is not a mod.
    #[error("{} has no `mod.toml` with the name of its folder", path.display())]
    Manifest {
        /// The folder.
        path: PathBuf,
        /// Why, when the file is there.
        #[source]
        source: Option<Box<toml::de::Error>>,
    },
    /// The files take too much room.
    #[error("{} cannot be sent", path.display())]
    Files {
        /// The folder.
        path: PathBuf,
        /// Why.
        #[source]
        source: PrizeFilesError,
    },
    /// A tournament gives something that is not there.
    #[error("no folder has what a tournament gives: `{name}`")]
    Missing {
        /// The name of the prize.
        name: String,
    },
}
