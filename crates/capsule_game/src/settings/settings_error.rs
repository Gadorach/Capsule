use std::io;
use std::path::PathBuf;

use thiserror::Error;

/// Why the settings cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SettingsError {
    /// The system does not say where the files of the player go.
    #[error("the system gives no folder for the settings")]
    NoFolder,
    /// The file cannot be read.
    #[error("cannot read `{}`", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The file cannot be written.
    #[error("cannot write `{}`", path.display())]
    Unwritable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The file is not valid.
    #[error("`{}` is not valid", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The save is not valid.
    #[error("`{}` is not valid", path.display())]
    InvalidSave {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: serde_json::Error,
    },
    /// The save cannot be turned into text.
    #[error("cannot turn the save into text")]
    SaveText(#[source] serde_json::Error),
    /// The settings cannot be turned into text.
    #[error("cannot turn the settings into text")]
    Text(#[from] toml::ser::Error),
}
