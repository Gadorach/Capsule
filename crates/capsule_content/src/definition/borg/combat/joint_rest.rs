use serde::{Deserialize, Serialize};

/// The tilt a joint goes to when nothing uses it, whatever its unit does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointRest {
    /// Tilt downwards, in degrees.
    pub pitch: f32,
    /// Turn towards it in a tick, in degrees.
    pub turn: f32,
    /// Stances of the unit in which the joint stays where it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_in: Vec<String>,
}
