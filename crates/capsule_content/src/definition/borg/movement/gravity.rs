use serde::{Deserialize, Serialize};

/// Falling.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gravity {
    /// Change of the vertical speed each tick during a jump.
    pub rising: f32,
    /// Change of the vertical speed each tick during a fall.
    pub falling: f32,
    /// Lowest vertical speed.
    pub terminal_speed: f32,
}
