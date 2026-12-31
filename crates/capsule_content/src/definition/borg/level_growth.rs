use serde::{Deserialize, Serialize};

/// What each level past the last one of a borg adds to what the borg has at the last one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelGrowth {
    /// Share of its hit points.
    pub health: f32,
    /// Share of the damage of its strikes.
    pub strikes: f32,
}
