use serde::{Deserialize, Serialize};

/// A sound a borg holds as long as it does something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgHum {
    /// Name of the held sound.
    pub sound: String,
    /// The one of a small unit, when it is not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub small: Option<String>,
    /// The one of a large unit, when it is not the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub large: Option<String>,
    /// Roles of its body during which it is heard, or nothing for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<String>,
    /// Roles of its body during which it is not heard.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quiet_roles: Vec<String>,
    /// Weapons with which it is heard, by the number the sequences give them, or nothing for all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapons: Vec<u32>,
    /// What its equipment does while it is heard, by the number the sequences give it, or nothing for everything.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub equipment: Vec<u32>,
    /// Movement that makes it, or nothing when it is heard without any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub movement: Option<HumMovement>,
}

/// How a joint moves to be heard.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HumMovement {
    /// The joint.
    pub joint: usize,
    /// Direction it goes in, forward or backward, along its own axes.
    pub axis: [f32; 3],
    /// Shortest distance it covers in a tick.
    pub distance: f32,
}
