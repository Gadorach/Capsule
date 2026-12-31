use serde::{Deserialize, Serialize};

/// Leaving the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jump {
    /// Speed upwards.
    pub speed: f32,
    /// Speed ahead when a direction is held.
    pub forward_speed: f32,
    /// Ticks the jump lasts when the button is released at once.
    pub short_ticks: u32,
    /// Ticks the jump lasts when the button is held.
    pub held_ticks: u32,
    /// Ticks from its start until the unit that falls from it can go up again.
    pub rest_ticks: u32,
    /// Acceleration in the air towards the wanted direction.
    pub air_control: f32,
}
