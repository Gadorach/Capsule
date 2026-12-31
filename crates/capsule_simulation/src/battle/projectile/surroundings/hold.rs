use glam::Vec3;

use super::Surroundings;
use crate::unit::UnitId;

/// A part of a unit that a projectile stays on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Hold {
    pub(super) unit: UnitId,
    /// Joint it stays on, or nothing for the feet of the unit.
    pub(super) joint: Option<usize>,
    /// Where it is along the axes of this joint.
    pub(super) offset: Vec3,
}

impl Hold {
    /// Holds a joint of a unit at a place of the world.
    pub(super) fn new(around: &Surroundings, (unit, joint): (UnitId, Option<usize>), place: Vec3) -> Self {
        let axes = around.units[unit.0].pose.joint(joint);
        Self {
            unit,
            joint,
            offset: axes.inverse().transform_point3(place),
        }
    }

    /// Where it is in the world.
    pub(super) fn place(&self, around: &Surroundings) -> Vec3 {
        let axes = around.units[self.unit.0].pose.joint(self.joint);
        axes.transform_point3(self.offset)
    }
}
