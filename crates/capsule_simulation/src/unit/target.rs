use glam::Vec3;

use super::{Struck, UnitId};

/// What a unit aims at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    /// What it aims at.
    pub(crate) what: Struck,
    /// The unit it aims at, or the one that has shot what it aims at.
    pub unit: UnitId,
    /// Place it aims at.
    pub point: Vec3,
    /// Place of its own body the unit aims from.
    pub origin: Vec3,
    /// Whether it is on its own team.
    pub is_ally: bool,
    /// Place of the feet of the target.
    pub feet: Vec3,
    /// Height of its body.
    pub height: f32,
}

impl Target {
    /// The unit it is, when it is not something that a unit has shot.
    #[must_use]
    pub const fn as_unit(&self) -> Option<UnitId> {
        self.what.as_unit()
    }

    /// The way to the target.
    pub(crate) fn way(&self) -> Vec3 {
        self.point - self.origin
    }
}
