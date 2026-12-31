use serde::{Deserialize, Serialize};

/// How a part floats after the body, whose joint only tells the place it goes to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FollowingPart {
    /// Share of the way to its place that it goes in a tick.
    pub share: f32,
    /// Angle its place turns by around the joint in a tick, in degrees.
    #[serde(default)]
    pub circling: f32,
    /// Angle it turns by in a tick, in degrees, or nothing when it faces the same way as the unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turning: Option<f32>,
    /// Height it goes up and down by.
    #[serde(default)]
    pub sway: f32,
    /// Angle a tick lasts in the wave of this movement, in degrees.
    #[serde(default)]
    pub sway_step: f32,
    /// Distance it stays within, instead of going to a place that turns with the joint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leash: Option<f32>,
    /// Part of the body whose place holds the leash, or nothing when the joint does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<String>,
}
