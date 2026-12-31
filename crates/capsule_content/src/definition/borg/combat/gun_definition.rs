use serde::{Deserialize, Serialize};

use super::{AimedJoint, GunRaising, GunZone};

/// A gun that turns to the target by itself, whatever the borg plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunDefinition {
    /// What it shoots when it is the nearest one to the target, or nothing when only some attacks use it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot: Option<String>,
    /// Joints that aim it, the last one being where its shots leave.
    #[serde(default)]
    pub joints: Vec<AimedJoint>,
    /// What raises it to the target at once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raised: Option<GunRaising>,
    /// Where a target must be for the gun to be chosen among others, any of these boxes being enough.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub covers: Vec<GunZone>,
}
