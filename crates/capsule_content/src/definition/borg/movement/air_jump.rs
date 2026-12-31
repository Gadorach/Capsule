use serde::{Deserialize, Serialize};

/// Jumping again in the air.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirJump {
    /// Jumps the borg can make before it lands.
    pub maximum: u32,
    /// Speed upwards.
    pub speed: f32,
    /// Ticks the jump lasts.
    pub ticks: u32,
    /// Ticks from its start until the unit that falls from it can go up again.
    pub rest_ticks: u32,
}
