use super::Ride;
use crate::arena::FloorPoint;

/// What a unit stands on or falls to.
#[derive(Debug, Clone, Copy)]
pub(super) struct StandingPoint {
    /// Where the place of the unit is once it stands there.
    pub(super) floor: FloorPoint,
    /// How far above that place it already holds the unit.
    pub(super) reach: f32,
    /// What carries the unit there, unless it is the floor of the stage.
    pub(super) ride: Option<Ride>,
}

impl StandingPoint {
    /// The floor of the stage, which only holds what touches it.
    pub(super) const fn stage(floor: FloorPoint) -> Self {
        Self {
            floor,
            reach: 0.0,
            ride: None,
        }
    }
}
