use glam::Vec3;

use super::UnitState;
use crate::arena::{Arena, FloorPoint, FloorSearch};

/// Looks for the ground under the feet of a unit.
pub(super) struct FootSearch<'a> {
    pub(super) arena: &'a Arena,
    pub(super) state: &'a UnitState,
    /// Height of the joint of a foot above the ground it stands on.
    pub(super) thickness: f32,
    /// How high the feet of the unit were a tick ago.
    pub(super) last_feet: f32,
    /// How high over the place of the unit a foot that the ground holds is at most.
    pub(super) highest: f32,
    /// How far down such a foot goes at most.
    pub(super) descent: f32,
}

impl FootSearch<'_> {
    /// The ground that holds the foot whose joint the clip puts at a place, if one does.
    pub(super) fn holder(&self, place: Vec3) -> Option<FloorPoint> {
        let sole = place.y - self.thickness;
        if sole - self.state.position.y > self.highest {
            return None;
        }
        Some(self.ground(place)).filter(|ground| sole - ground.height <= self.descent)
    }

    /// The ground under a foot, a unit that something else than the stage carries having its own height as ground.
    fn ground(&self, place: Vec3) -> FloorPoint {
        if self.state.stands_on_carrier() {
            return FloorPoint {
                height: self.state.position.y,
                normal: Vec3::Y,
            };
        }
        let search = FloorSearch {
            place,
            reach: self.thickness,
            feet: self.last_feet,
            descent: (self.last_feet - self.state.feet().y).max(0.0),
        };
        self.arena.floor_for(search)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::test_arena::two_floors;
    use crate::unit::{CarrierId, Ride, UnitId};

    const THICKNESS: f32 = 5.0;
    const HIGHEST: f32 = 10.0;
    const DESCENT: f32 = 20.0;

    /// Height of the ground that holds a foot of a unit whose joint is at a height, if one does.
    fn holder(state: &UnitState, foot: f32) -> Option<f32> {
        let search = FootSearch {
            arena: &two_floors(),
            state,
            thickness: THICKNESS,
            last_feet: state.position.y,
            highest: HIGHEST,
            descent: DESCENT,
        };
        search.holder(Vec3::Y * foot).map(|ground| ground.height)
    }

    fn at(height: f32) -> UnitState {
        UnitState {
            position: Vec3::Y * height,
            ..UnitState::default()
        }
    }

    #[test]
    fn a_floor_only_holds_the_feet_near_it() {
        assert_eq!(holder(&at(100.0), 108.0), Some(100.0));
        assert_eq!(holder(&at(100.0), 101.0), Some(100.0));
        assert_eq!(holder(&at(100.0), 116.0), None, "it is raised");
        assert_eq!(holder(&at(130.0), 130.0), None, "it is far from the floor");
    }

    #[test]
    fn a_unit_that_something_carries_has_its_place_as_ground() {
        for carrier in [CarrierId::Unit(UnitId(1)), CarrierId::Solid(0)] {
            let mut unit = at(150.0);
            unit.ride = Some(Ride { carrier, platform: 0 });
            assert_eq!(holder(&unit, 152.0), Some(150.0));
        }
    }
}
