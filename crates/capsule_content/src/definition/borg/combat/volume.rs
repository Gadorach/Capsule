use serde::{Deserialize, Serialize};

use super::Shape;

/// A volume that follows a unit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Volume {
    /// Joint of the body it follows, or nothing to follow the unit as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<usize>,
    /// Position relative to the joint.
    #[serde(default)]
    pub centre: [f32; 3],
    /// Its form.
    #[serde(flatten)]
    pub shape: Shape,
}
