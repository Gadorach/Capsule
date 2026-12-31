use std::path::PathBuf;

use thiserror::Error;

use super::BoundKey;
use crate::settings::SettingsError;

/// Why the keys and the buttons are unknown, or cannot be changed.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BindingsError {
    /// A file cannot be read or written.
    #[error(transparent)]
    File(#[from] SettingsError),
    /// The file is not a TOML file.
    #[error("`{}` is not valid", path.display())]
    Unparsable {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml_edit::TomlError>,
    },
    /// The file names an unknown key or an unknown control.
    #[error("`{}` is not valid", path.display())]
    Invalid {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The file has something else where the keys go.
    #[error("`{}` has something else than keys in `{section}`", path.display())]
    Misshapen {
        /// The file.
        path: PathBuf,
        /// Where the keys go.
        section: String,
    },
    /// A key has no name in the file.
    #[error("the key `{key:?}` has no name")]
    Unnamed {
        /// The key.
        key: BoundKey,
        /// The failure.
        #[source]
        source: toml_edit::ser::Error,
    },
}
