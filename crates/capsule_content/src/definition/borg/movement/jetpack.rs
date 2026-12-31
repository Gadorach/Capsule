use serde::{Deserialize, Serialize};

/// Flying while the jump button is held.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jetpack {
    /// Acceleration.
    pub thrust: f32,
    /// Lean of the thrust when a direction is held, in degrees from the vertical.
    pub angle: f32,
    /// Share of the angle to the wanted direction covered each tick.
    pub turn_rate: f32,
}
