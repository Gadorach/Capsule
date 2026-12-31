use serde::{Deserialize, Serialize};

use super::{DrawnTurn, ShotDistance};

/// The camera comes from far above the unit to the nearest distance of its borg.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproachShot {
    /// Ticks it takes.
    pub ticks: u32,
    /// Distance it comes from.
    pub distance: ShotDistance,
    /// Tilt of the place it comes from.
    pub pitch: DrawnTurn,
    /// Turn from the side it comes from to the one it ends on.
    pub side: DrawnTurn,
}
