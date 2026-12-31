use serde::{Deserialize, Serialize};

use super::{DrawnTurn, ShotDistance};

/// The camera goes straight from one side of the unit to another, over the floor.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TravelShot {
    /// Distance from the unit of both ends of its way.
    pub distance: ShotDistance,
    /// Height above the floor.
    pub height: f32,
    /// Turn from the side it starts on to the one it ends on.
    pub side: DrawnTurn,
}
