use serde::{Deserialize, Serialize};

/// A leap that goes up, then down as much.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageLeap {
    /// Distance above the target of the place the vertical speed is for.
    pub above: f32,
    /// Ticks the way to that place would take at that speed, and ticks the leap takes.
    pub ticks: f32,
}
