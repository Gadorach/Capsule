use glam::Vec3;
use rhai::{Dynamic, Engine};

use super::{Struck, Target, UnitId};

const EXPECTED: &str = "something the unit can aim at, or nothing";

/// Something a unit can aim at: another unit, or something that one has shot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Aimable {
    /// What it is.
    pub(crate) what: Struck,
    /// The unit it is, or that has shot it.
    pub(crate) unit: UnitId,
    /// Where its feet are, or where it is when it is not a unit.
    pub(crate) place: Vec3,
    /// Middle of the part that is aimed at.
    pub(crate) centre: Vec3,
    /// Distance from the middle of this part to its surface.
    pub(crate) radius: f32,
    /// Height of the hips of a unit.
    pub(crate) hip_height: f32,
    /// Height of a unit.
    pub(crate) height: f32,
}

impl Aimable {
    /// What a unit that measures the distances from a place aims at.
    pub(crate) const fn seen_from(&self, origin: Vec3, is_ally: bool) -> Target {
        Target {
            what: self.what,
            unit: self.unit,
            point: self.centre,
            origin,
            is_ally,
            feet: self.place,
            height: self.height,
        }
    }

    /// Lets the scripts read what a unit can aim at.
    pub(crate) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("Aimable")
            .register_get("place", |aimable: &mut Self| aimable.place)
            .register_get("centre", |aimable: &mut Self| aimable.centre)
            .register_get("is_thing", |aimable: &mut Self| {
                matches!(aimable.what, Struck::Thing(_))
            });
    }
}

impl From<Target> for Aimable {
    fn from(target: Target) -> Self {
        Self {
            what: target.what,
            unit: target.unit,
            place: target.feet,
            centre: target.point,
            radius: 0.0,
            hip_height: 0.0,
            height: target.height,
        }
    }
}

/// What a script gives something to aim at, or nothing.
pub(crate) fn aimable(value: Dynamic) -> Result<Option<Aimable>, &'static str> {
    if value.is_unit() {
        Ok(None)
    } else {
        value.try_cast().map(Some).ok_or(EXPECTED)
    }
}
