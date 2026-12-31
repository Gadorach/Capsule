use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the disc becomes the vibration of the controllers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RumbleBindings {
    /// Table that receives the patterns.
    pub id: DefinitionId,
    /// Number of patterns.
    pub pattern_count: u32,
}
