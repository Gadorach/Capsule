use serde::{Deserialize, Serialize};

/// How a broken obstacle comes back.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstacleReturn {
    /// Ticks after which it starts to rise.
    pub wait_ticks: u32,
    /// How far under its place it starts from.
    pub depth: f32,
    /// Ticks it takes to be back at its place.
    pub rise_ticks: u32,
}
