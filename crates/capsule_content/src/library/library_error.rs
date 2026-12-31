use thiserror::Error;

use capsule_disc::archive::AfsArchiveError;
use capsule_disc::image::DiscImageError;

use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::layer::{DefinitionKey, LayerError};
use crate::modification::ModificationError;

/// Why the content of the game cannot be loaded.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LibraryError {
    /// The disc cannot be read.
    #[error(transparent)]
    Disc(#[from] DiscImageError),
    /// The archive of the disc cannot be read.
    #[error(transparent)]
    Archive(#[from] AfsArchiveError),
    /// The disc cannot be imported.
    #[error("cannot import the disc")]
    Import(#[from] ImportError),
    /// The definitions of a layer cannot be read or merged.
    #[error(transparent)]
    Layer(#[from] LayerError),
    /// The mods cannot be loaded.
    #[error(transparent)]
    Modification(#[from] ModificationError),
    /// A definition has a missing, unknown or wrong field.
    #[error("in `{key}` (from {}), at `{field}`", layers.join(", "))]
    InvalidDefinition {
        /// The definition.
        key: DefinitionKey,
        /// Layers the definition comes from.
        layers: Vec<String>,
        /// Path of the wrong field.
        field: String,
        /// The failure.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// A definition refers to one that does not exist.
    #[error("`{key}` refers to `{target}`, which does not exist")]
    MissingTarget {
        /// The definition.
        key: DefinitionKey,
        /// What it refers to.
        target: DefinitionKey,
    },
    /// Nothing tells how the picture of the game is.
    #[error("the definition `pictures/{name}` does not exist")]
    MissingPicture {
        /// Name of the definition.
        name: &'static str,
    },
    /// A projectile of a borg refers to one that does not exist.
    #[error(
        "a projectile of the borg `{borg}` refers to the projectile `{projectile}`, which does not exist"
    )]
    MissingProjectile {
        /// The borg.
        borg: DefinitionId,
        /// What it refers to.
        projectile: String,
    },
    /// A borg does not tell one of its attacks.
    #[error("the borg `{borg}` has no plan for its attack `{role}`")]
    MissingPlan {
        /// The borg.
        borg: DefinitionId,
        /// Role of the attack.
        role: String,
    },
    /// A behaviour refers to a phase it does not have.
    #[error("the behaviour `{behaviour}` refers to the phase `{phase}`, which does not exist")]
    MissingPhase {
        /// The behaviour.
        behaviour: DefinitionId,
        /// What it refers to.
        phase: String,
    },
    /// A definition the game needs is missing.
    #[error("the definition `{key}` is missing")]
    MissingDefinition {
        /// The definition.
        key: DefinitionKey,
    },
    /// The identifier is not the one of a definition.
    #[error("no definition is named `{id}`")]
    UnknownId {
        /// The identifier.
        id: DefinitionId,
    },
}
