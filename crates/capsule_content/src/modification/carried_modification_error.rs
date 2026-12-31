use std::str::Utf8Error;

use thiserror::Error;

use super::Modification;
use crate::definition::common::DefinitionId;

/// Why some files are not a mod that can stay in memory.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CarriedModificationError {
    /// No file tells about the mod.
    #[error("the files have no `{}`", Modification::MANIFEST_FILE)]
    MissingManifest,
    /// The manifest is not a text.
    #[error("cannot read `{}`", Modification::MANIFEST_FILE)]
    UnreadableManifest(#[from] Utf8Error),
    /// The manifest is not valid.
    #[error("cannot parse `{}`", Modification::MANIFEST_FILE)]
    InvalidManifest(#[source] Box<toml::de::Error>),
    /// The mod needs another one, which the player can lack.
    #[error("the mod `{id}` cannot need the mod `{needed}`")]
    Dependent {
        /// The mod.
        id: DefinitionId,
        /// What it needs.
        needed: DefinitionId,
    },
}
