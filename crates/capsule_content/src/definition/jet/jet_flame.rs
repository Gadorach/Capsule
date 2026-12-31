use serde::{Deserialize, Serialize};

use crate::asset::PictureReference;

/// A flame of a jet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetFlame {
    /// What shows it, its Y axis going away from the end of the flame.
    pub picture: PictureReference,
    /// Joint of the body it comes out of, or nothing for the place of what carries it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<usize>,
    /// Part of the body it comes out of instead of a joint, by its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    /// Position relative to the joint.
    pub offset: [f32; 3],
    /// Angles around X, then around the Y and the Z axes it has once turned, in degrees.
    pub rotation: [f32; 3],
    /// Greatest angle between its own direction and the one the movement of the unit gives it, in degrees.
    pub bend: f32,
    /// Size of what shows it.
    pub size: f32,
}
