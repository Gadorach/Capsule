use serde::{Deserialize, Serialize};

use super::{DrawnTurn, ShotDistance};

/// The camera looks at the unit from above, and sometimes goes over it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DriftShot {
    /// Ticks it lasts.
    pub ticks: u32,
    /// Distance from the unit.
    pub distance: ShotDistance,
    /// Tilt of its place.
    pub pitch: DrawnTurn,
    /// Distance it goes over each tick when it moves, which it does one time out of two.
    pub speed: f32,
    /// Turn from its side of the unit to the way it goes, on one side or the other.
    pub turn: f32,
}
