use capsule_content::definition::common::DefinitionId;
use capsule_content::layer::DefinitionKey;
use thiserror::Error;

use crate::script::ScriptError;

/// Why a battle cannot go on.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum BattleError {
    /// A script fails.
    #[error("a script failed")]
    Script(#[from] ScriptError),
    /// A battle needs a definition that does not exist.
    #[error("`{key}` does not exist")]
    UnknownDefinition {
        /// The definition.
        key: DefinitionKey,
    },
    /// Something shows an effect that does not exist.
    #[error("the effect `{name}` does not exist")]
    UnknownEffect {
        /// Its name.
        name: String,
    },
    /// The plan of a battle has a borg nobody loaded.
    #[error("the borg `{borg}` is not loaded")]
    UnloadedBorg {
        /// The borg.
        borg: DefinitionId,
    },
    /// A borg turns into something that is not a loaded borg.
    #[error("the borg `{borg}` turns into `{form}`, which is not loaded")]
    UnknownForm {
        /// The borg.
        borg: DefinitionId,
        /// What it turns into.
        form: String,
    },
    /// A script or a strike gives a condition the rules do not have.
    #[error("the rules have no condition `{name}`")]
    UnknownCondition {
        /// The condition.
        name: String,
    },
    /// A borg has no hit points for a colour.
    #[error("the borg `{borg}` has no hit points for the colour `{colour}`")]
    MissingHealth {
        /// The borg.
        borg: DefinitionId,
        /// The colour.
        colour: String,
    },
    /// A borg has no action for a role it needs.
    #[error("the borg `{borg}` has no action for the role `{role}`")]
    MissingRole {
        /// The borg.
        borg: DefinitionId,
        /// The role.
        role: String,
    },
}
