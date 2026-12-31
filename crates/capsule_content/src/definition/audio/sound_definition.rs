use serde::{Deserialize, Serialize};

use super::SoundLayer;
use crate::definition::common::DefinitionId;

/// A short sound.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundDefinition {
    /// Number the game knows it by, or nothing when only its identifier is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// Files that are played together.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<SoundLayer>,
    /// Sounds that end when it starts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends: Vec<DefinitionId>,
}
