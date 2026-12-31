use serde::{Deserialize, Serialize};

/// Quick step on the ground in one direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashStep {
    /// Speed at the start.
    pub speed: f32,
    /// Change of the speed each tick.
    pub acceleration: f32,
    /// Lowest speed.
    pub minimum_speed: f32,
    /// Ticks the step can be held.
    pub hold_ticks: f32,
}
