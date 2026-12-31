use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// What asks the camera to show what a unit does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraCue {
    /// The ways to show it.
    pub shots: DefinitionId,
    /// Ticks it lasts at most, or nothing to follow the way that is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u32>,
}
