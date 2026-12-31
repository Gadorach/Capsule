use serde::{Deserialize, Serialize};

/// Another place of a part of a borg, while the borg holds some weapons.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DrawnPlace {
    /// Numbers of the weapons it is there for.
    pub weapons: Vec<u32>,
    /// Those it is there for once the pose is turned to its other side, or nothing when they are the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirrored_weapons: Option<Vec<u32>>,
    /// Joint of the body that holds it there.
    pub joint: usize,
    /// Position relative to this joint.
    #[serde(default)]
    pub translation: [f32; 3],
    /// Angles around X, Y and Z, in degrees.
    #[serde(default)]
    pub rotation: [f32; 3],
}
