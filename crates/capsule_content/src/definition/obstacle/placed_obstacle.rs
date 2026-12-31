use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// An obstacle at its place on a stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedObstacle {
    /// The obstacle.
    pub obstacle: DefinitionId,
    /// Where it stands.
    pub position: [f32; 3],
    /// Where the piece that lies under it is.
    pub base_position: [f32; 3],
    /// Angle it is turned by around the vertical, in degrees.
    #[serde(default)]
    pub turn: f32,
    /// The group it comes and goes with where groups take turns, or nothing when it is always there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<usize>,
}
