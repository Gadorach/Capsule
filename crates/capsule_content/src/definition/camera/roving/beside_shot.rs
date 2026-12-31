use serde::{Deserialize, Serialize};

use super::DrawnTurn;

/// The camera stays in front of the unit and turns with it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BesideShot {
    /// Ticks it lasts.
    pub ticks: u32,
    /// Distance from the unit, in distances the camera shows its borg from at the end of a battle.
    pub distance: f32,
    /// Turn from the way the unit faces.
    pub side: DrawnTurn,
}
