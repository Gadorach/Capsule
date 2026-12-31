use serde::{Deserialize, Serialize};

/// What raises a gun to the target at once, whether something else aims it or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GunRaising {
    /// Projectiles of the borg that raise it as they leave.
    pub by: Vec<String>,
    /// Whether they do when the unit is in the air too.
    #[serde(default = "always")]
    pub in_air: bool,
}

const fn always() -> bool {
    true
}
