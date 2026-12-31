use serde::{Deserialize, Serialize};

use super::OrbitDefinition;

/// How the camera shows the end of a battle: the last blow, the one who has struck it, then each unit.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndDefinition {
    /// Distance from the victim of the last blow, in shares of the height of its body.
    pub blow_distance: f32,
    /// Height of the point of the victim the camera looks at, in shares of the height its usual camera looks at.
    pub blow_height: f32,
    /// Share of the way to the victim the camera turns each tick.
    pub blow_follow: f32,
    /// Ticks the camera takes to go to the striker.
    pub striker_ticks: u32,
    /// Height of the point of the striker the camera looks at, in shares of the height its usual camera looks at.
    pub striker_height: f32,
    /// Share of the way to its place the camera then covers each tick.
    pub striker_follow: f32,
    /// Smallest height above the floor of the camera that shows the striker.
    pub floor_margin: f32,
    /// How it turns around a unit of the winners.
    pub winner: OrbitDefinition,
    /// How it turns around another unit that is still there.
    pub loser: OrbitDefinition,
    /// How it turns around the place of a unit that has left.
    pub absent: OrbitDefinition,
}
