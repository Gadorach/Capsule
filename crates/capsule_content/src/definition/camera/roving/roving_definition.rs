use serde::{Deserialize, Serialize};

use super::{ApproachShot, BesideShot, DrawnTurn, DriftShot, RovingShot, StillShot, TravelShot};

/// How the camera goes from unit to unit by itself while nobody plays.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RovingDefinition {
    /// Ticks it stays with a unit at most.
    pub ticks: u32,
    /// The shots luck chooses from.
    pub draws: Vec<RovingShot>,
    /// Side of the unit a shot starts from, when it is not the one away from its target.
    pub side: DrawnTurn,
    /// Greatest distance from the unit.
    pub farthest: f32,
    /// Share of the way to the height it looks at that it covers each tick.
    pub height_follow: f32,
    /// What that height is multiplied by at each tick of the shots that look lower.
    pub low_height: f32,
    /// Smallest height over the floor.
    pub floor_margin: f32,
    /// How far over the top of the stage it can go.
    pub top_margin: f32,
    /// How far from the sides of the stage it can go.
    pub side_margin: f32,
    /// How far from the middle of the stage a camera that travels can go.
    pub reach: f32,
    /// How it stays where it is.
    pub still: StillShot,
    /// How it comes nearer.
    pub approach: ApproachShot,
    /// How it goes by.
    pub travel: TravelShot,
    /// How it stays in front of the unit.
    pub beside: BesideShot,
    /// How it looks from above.
    pub drift: DriftShot,
}
