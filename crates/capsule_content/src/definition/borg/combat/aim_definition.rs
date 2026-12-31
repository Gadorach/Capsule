use serde::{Deserialize, Serialize};

use super::HeadLook;

/// How a borg aims at its target.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AimDefinition {
    /// Joint the distances to the targets are measured from, or nothing for the feet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<usize>,
    /// Joint that tilts the whole body up or down to the target, or nothing when it never does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tilting_joint: Option<usize>,
    /// Largest turn in a tick, in degrees.
    pub turn_rate: f32,
    /// Largest turn in a tick before it strikes, in degrees.
    pub strike_turn_rate: f32,
    /// Joint that turns the upper body to the target, or nothing when none does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waist: Option<usize>,
    /// How the joint of its head turns to the target, or nothing when it only follows the clips.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<HeadLook>,
    /// Angles beyond which a target is behind for an attack that starts, in degrees, that of the right first.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sight: Option<[f32; 2]>,
}
