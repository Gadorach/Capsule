use std::io;
use std::path::PathBuf;

use thiserror::Error;

use super::ArrayFileError;

/// Why the changes of a model cannot be read or written.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EditFileError {
    /// A file cannot be read.
    #[error("cannot read `{}`", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// A file cannot be written.
    #[error("cannot write `{}`", path.display())]
    Unwritable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The file that tells the changes is not valid.
    #[error("`{}` does not tell the changes of a model", path.display())]
    Sheet {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The changes cannot be turned into text.
    #[error("cannot turn the changes into text")]
    Text(#[from] toml::ser::Error),
    /// The file of the arrays is not valid.
    #[error("cannot use `{}`", path.display())]
    Arrays {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: ArrayFileError,
    },
    /// The changes cannot be turned into bytes.
    #[error("cannot turn the changes into bytes")]
    Bytes(#[source] ArrayFileError),
}
