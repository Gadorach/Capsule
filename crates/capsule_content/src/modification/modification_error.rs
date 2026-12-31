use std::io;
use std::path::PathBuf;

use thiserror::Error;

use crate::definition::common::DefinitionId;

/// Why the mods cannot be loaded.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ModificationError {
    /// A file or a folder cannot be read.
    #[error("cannot read `{path}`", path = path.display())]
    Unreadable {
        /// The file or the folder.
        path: PathBuf,
        /// The failure.
        #[source]
        source: io::Error,
    },
    /// The manifest is not valid.
    #[error("cannot parse `{path}`", path = path.display())]
    InvalidManifest {
        /// The manifest.
        path: PathBuf,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// Two mods have the same name.
    #[error("two mods are named `{id}`: `{first}` and `{second}`", first = first.display(), second = second.display())]
    Duplicate {
        /// The shared name.
        id: DefinitionId,
        /// Folder of a mod.
        first: PathBuf,
        /// Folder of the other mod.
        second: PathBuf,
    },
    /// A mod needs another one that is missing.
    #[error("the mod `{id}` needs the mod `{missing}`")]
    MissingRequirement {
        /// The mod.
        id: DefinitionId,
        /// What it needs.
        missing: DefinitionId,
    },
    /// Two mods cannot be used together.
    #[error("the mod `{id}` cannot be used with the mod `{other}`")]
    Conflict {
        /// The mod.
        id: DefinitionId,
        /// The mod it refuses.
        other: DefinitionId,
    },
    /// Mods wait for each other.
    #[error("these mods must all be loaded after each other: {}", list(ids))]
    Circle {
        /// The mods.
        ids: Vec<DefinitionId>,
    },
}

fn list(ids: &[DefinitionId]) -> String {
    let names: Vec<_> = ids.iter().map(DefinitionId::as_str).collect();
    names.join(", ")
}
