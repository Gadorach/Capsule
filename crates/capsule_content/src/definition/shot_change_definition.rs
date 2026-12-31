use serde::{Deserialize, Serialize};

use super::common::DefinitionId;

/// How far the speed or the size of a shot changes, little by little.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShotChangeDefinition {
    /// What it is multiplied by in the end.
    pub share: f32,
    /// What each tick multiplies a speed by, or adds to a size or takes from it.
    pub step: f32,
    /// Size it stops at, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f32>,
    /// What appears where the shot goes through the field, if anything does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<DefinitionId>,
}
