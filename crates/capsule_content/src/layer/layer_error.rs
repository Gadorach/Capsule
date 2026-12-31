use std::io;
use std::path::PathBuf;

use thiserror::Error;

use super::DefinitionKey;
use crate::definition::UnknownDefinitionKind;
use crate::definition::common::InvalidDefinitionId;

/// Why the definitions of a layer cannot be used.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LayerError {
    /// A file or a folder cannot be read.
    #[error("cannot read `{path}`", path = path.display())]
    Unreadable {
        /// The file or the folder.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The folder matches no kind of definition.
    #[error("cannot use the folder `{path}`", path = path.display())]
    UnknownKind {
        /// The folder.
        path: PathBuf,
        /// The failure.
        #[source]
        source: UnknownDefinitionKind,
    },
    /// The file name cannot name a definition.
    #[error("cannot use the name of `{path}`", path = path.display())]
    InvalidName {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: InvalidDefinitionId,
    },
    /// The file is not valid TOML.
    #[error("cannot parse `{path}`", path = path.display())]
    Syntax {
        /// The file.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// The `based_on` field does not name a definition.
    #[error("`based_on` of `{key}` in `{layer}` must be the name of a definition, or a list of names")]
    InvalidBase {
        /// The definition.
        key: DefinitionKey,
        /// The layer it is in.
        layer: String,
    },
    /// The definition is based on one that does not exist, or on itself.
    #[error("`{key}` in `{layer}` is based on `{base}`, which does not exist or depends on it")]
    MissingBase {
        /// The definition.
        key: DefinitionKey,
        /// The layer it is in.
        layer: String,
        /// The definition it is based on.
        base: String,
    },
}
