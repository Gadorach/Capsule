use serde::{Deserialize, Serialize};

use super::{DrawnTurn, ShotDistance};

/// The camera stays where it is put and turns to the body of the unit.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StillShot {
    /// Distance from the unit.
    pub distance: ShotDistance,
    /// Height above the feet of the unit.
    pub height: f32,
    /// Turn from the side of the unit that is away from its target.
    pub side: DrawnTurn,
}
