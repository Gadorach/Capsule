use serde::{Deserialize, Serialize};

/// When the stick counts as pushed at once, which starts the quick moves.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StickPushDefinition {
    /// Tilt a push leaves from, from 0 to 1.
    pub from: f32,
    /// Tilt it has to reach, from 0 to 1.
    pub to: f32,
    /// Ticks it may take when it only goes ahead or back, the one that leaves included.
    pub ahead_ticks: u32,
    /// Ticks it may take when it goes to a side, the one that leaves included.
    pub side_ticks: u32,
    /// Ticks it waits for a move that uses it, the one that ends it included.
    pub wait_ticks: u32,
}
