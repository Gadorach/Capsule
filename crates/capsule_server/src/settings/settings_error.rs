use std::io;
use std::path::PathBuf;

use capsule_network::service::TournamentNameError;

/// The server cannot be made as its files tell.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// A file or a folder cannot be read.
    #[error("cannot read {}", path.display())]
    Unreadable {
        /// Which one.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A file cannot be written.
    #[error("cannot write {}", path.display())]
    Unwritable {
        /// Which one.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// A file is not valid.
    #[error("{} is not valid", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The name of the file of a tournament is not one.
    #[error("{} has not the name of a tournament", path.display())]
    Name {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: TournamentNameError,
    },
    /// A tournament has too many players, or too few of them.
    #[error("{} has a size, a `least` or an `every_days` that no tournament can have", path.display())]
    Tournament {
        /// The file.
        path: PathBuf,
    },
    /// The key of the server is damaged.
    #[error("{} is not the key of a server", path.display())]
    Key {
        /// The file.
        path: PathBuf,
    },
}
