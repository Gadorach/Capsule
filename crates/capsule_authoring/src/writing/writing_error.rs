use std::io;
use std::path::PathBuf;

use thiserror::Error;
use toml_edit::TomlError;

/// Why the files of a mod cannot be changed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum WritingError {
    /// A file cannot be read.
    #[error("cannot read `{}`", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// Somebody has written something that cannot be read in a file.
    #[error("cannot parse `{}`", path.display())]
    Syntax {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: TomlError,
    },
}
