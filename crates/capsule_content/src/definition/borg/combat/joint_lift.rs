use serde::{Deserialize, Serialize};

/// How a joint is lifted to throw something high, instead of pointing at the target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointLift {
    /// Projectile of the borg that the joint brings down on the target, or nothing to go to the lowest tilt it can have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projectile: Option<String>,
    /// Longest way that its last turn covers at once, in degrees, the joint being there when it does.
    #[serde(default)]
    pub last_turn: f32,
}
