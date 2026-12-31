use std::io;
use std::path::PathBuf;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::LibraryError;
use capsule_model::DecodeError;

/// Why the look cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum LauncherLookError {
    /// A file cannot be read.
    #[error("cannot read `{}`", path.display())]
    Unreadable {
        /// The file.
        path: PathBuf,
        /// What the system answers.
        source: io::Error,
    },
    /// A table is not valid.
    #[error("`{}` is not valid", path.display())]
    InvalidTable {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        source: Box<toml::de::Error>,
    },
    /// The shapes or the name of the game cannot be read.
    #[error("`{}` cannot be used", path.display())]
    InvalidAsset {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        source: DecodeError,
    },
    /// What tells the letters cannot be used.
    #[error("the letterings cannot be used")]
    InvalidLetterings(#[from] LibraryError),
    /// Nothing tells how some words are written.
    #[error("the definition `letterings/{style}` does not exist")]
    UnknownLettering {
        /// Name of the definition.
        style: DefinitionId,
    },
    /// A shape is not where the look tells.
    #[error("`{}` has no shape {place}", path.display())]
    MissingShape {
        /// The file.
        path: PathBuf,
        /// Its position.
        place: usize,
    },
}
