use serde::{Deserialize, Serialize};

/// How the bodies that rest on the ground lean with it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundTiltDefinition {
    /// Most they lean, in degrees.
    pub limit: f32,
    /// Most this changes in a tick, in degrees.
    pub speed: f32,
}
