use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// What two borgs become together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FusionResult {
    /// The borg they are, which one of them moves.
    pub into: DefinitionId,
    /// What the other one is meanwhile: it only attacks.
    pub rider: DefinitionId,
}
