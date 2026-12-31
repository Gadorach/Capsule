use serde::{Deserialize, Serialize};

/// When the legs turn to the target while the upper body attacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegsTurning {
    /// Never.
    #[default]
    Never,
    /// All the time, without changing where the unit goes.
    Always,
    /// When a unit that falls or jumps has its target behind, which also changes where it goes.
    BehindInAir,
}
