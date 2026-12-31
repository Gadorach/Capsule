use serde::{Deserialize, Serialize};

use super::{Circling, DashStep};

/// Quick step on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dash {
    /// Straight ahead.
    pub forward: DashStep,
    /// To a side.
    pub side: DashStep,
    /// Backwards.
    pub back: DashStep,
    /// How it goes around the target.
    #[serde(default)]
    pub circling: Circling,
    /// Whether the borg faces where the player looks at once.
    #[serde(default)]
    pub faces_ahead: bool,
    /// Whether the borg slides at the end until it is as slow as its clip.
    #[serde(default)]
    pub slides: bool,
    /// Whether the borg can jump before the end.
    #[serde(default)]
    pub can_jump: bool,
}
