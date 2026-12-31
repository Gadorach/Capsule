use serde::{Deserialize, Serialize};

/// How a unit that flies slows down near its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FlightSlowing {
    /// Distance to the target in space under which it does.
    pub within: f32,
    /// Speed it loses in a tick.
    pub loses: f32,
    /// Speed it keeps.
    pub least: f32,
}
