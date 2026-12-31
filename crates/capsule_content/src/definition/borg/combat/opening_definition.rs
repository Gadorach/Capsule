use serde::{Deserialize, Serialize};

/// A part of a body that opens to let something in or out.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningDefinition {
    /// Slot of the joint that turns.
    pub joint: usize,
    /// How far the joint tilts forwards once it is open, in degrees.
    pub tilt: f32,
    /// Ticks it takes to open, and to close.
    pub ticks: u32,
    /// Ticks it stays open after something has asked for it.
    pub held_ticks: u32,
}
