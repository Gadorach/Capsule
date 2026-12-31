use serde::{Deserialize, Serialize};

/// How a projectile that falls on its way flies.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobDefinition {
    /// What each tick takes from its vertical speed, when it leaves.
    pub gravity: f32,
    /// Greatest angle it is thrown at when it is raised or its gun lifted, in degrees above the ground.
    pub greatest_angle: f32,
    /// Smallest gravity that brings it down on its target.
    pub least_gravity: f32,
    /// Greatest gravity that brings it down on its target.
    pub greatest_gravity: f32,
    /// Largest change of its gravity at once.
    pub gravity_step: f32,
    /// What each tick adds to its gravity as long as it follows no target.
    #[serde(default)]
    pub unaimed_gain: f32,
    /// How it is raised when it leaves, or nothing to follow its axis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raising: Option<LobRaising>,
}

/// How a projectile leaves at the angle that takes it to its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobRaising {
    /// What raises its axis, or nothing when it leaves along the ground to its target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hinge: Option<LobHinge>,
}

/// The line around which the axis of a projectile that leaves is raised.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LobHinge {
    /// Joint the axis of the projectile belongs to.
    pub joint: usize,
    /// Axis of the joint it turns around.
    pub around: [f32; 3],
}
