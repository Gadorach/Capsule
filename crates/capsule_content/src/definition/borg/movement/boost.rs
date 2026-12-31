use serde::{Deserialize, Serialize};

/// Quick move in the air.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boost {
    /// Speed ahead at the start.
    pub speed: f32,
    /// Change of the speed ahead each tick.
    pub acceleration: f32,
    /// Speed upwards at the start.
    pub vertical_speed: f32,
    /// Change of the vertical speed each tick.
    pub gravity: f32,
    /// Ticks the change of speed lasts, and the whole move with it unless it lasts until the gauge is empty.
    pub ticks: f32,
    /// Share of the angle to the wanted direction covered each tick.
    pub turn_rate: f32,
    /// Whether the move goes on until the gauge is empty.
    pub until_empty: bool,
}
