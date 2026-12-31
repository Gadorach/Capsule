use glam::Vec3;

use crate::arena::StageSphere;
use crate::battle::BattleUnit;
use crate::unit::CarrierId;

/// What the stage does to a unit in a tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in crate::battle) struct KeptBody {
    /// What the walls and the ceilings keep out, where it was before they push it.
    pub(in crate::battle) spheres: Vec<StageSphere>,
    /// Height it had before that, when it stands on another unit or on something that has been shot.
    pub(in crate::battle) perch: Option<f32>,
    /// How far the other bodies have pushed it.
    pub(in crate::battle) crowding: Vec3,
    /// Whether nothing moves it, however strong.
    pub(in crate::battle) is_immovable: bool,
    /// Number of the unit it stands on, if it does.
    pub(in crate::battle) carrier: Option<usize>,
    /// How far the walls and the ceilings have pushed it.
    pub(in crate::battle) movement: Vec3,
    pub(in crate::battle) touches_wall: bool,
    /// Number of times a wall has pushed it.
    pub(in crate::battle) wall_pushes: u32,
    pub(in crate::battle) touches_ceiling: bool,
    /// How far down the push of a ceiling that goes the furthest down has gone.
    pub(in crate::battle) press: f32,
    /// How far the floor has raised it.
    pub(in crate::battle) rise: f32,
}

impl KeptBody {
    /// A unit that the stage has not touched yet, which nothing moves when it weighs as much as `immovable_weight`.
    pub(super) fn new(unit: &BattleUnit, immovable_weight: f32) -> Self {
        if !unit.is_walled() {
            return Self::default();
        }
        let state = unit.state();
        Self {
            spheres: unit.stage_spheres(),
            perch: state.ride.map(|_| state.position.y),
            crowding: state.crowding,
            is_immovable: unit.profile().borg.body.weight >= immovable_weight,
            carrier: state.ride.and_then(|ride| match ride.carrier {
                CarrierId::Unit(unit) => Some(unit.0),
                CarrierId::Shot(_) | CarrierId::Solid(_) => None,
            }),
            ..Self::default()
        }
    }

    /// One of its spheres, where the stage has pushed it until now.
    pub(super) fn sphere(&self, number: usize) -> StageSphere {
        let sphere = self.spheres[number];
        StageSphere {
            centre: sphere.centre + self.movement,
            ..sphere
        }
    }
}
