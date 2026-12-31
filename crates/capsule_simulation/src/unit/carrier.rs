use glam::Vec3;

use super::{CarrierId, Ride, UnitId};
use crate::arena::StandingPlatform;

/// Something the units can stand on.
#[derive(Debug, Clone)]
pub(crate) struct Carrier {
    id: CarrierId,
    /// The parts of it that carry, in the order of its definition.
    platforms: Vec<StandingPlatform>,
}

impl Carrier {
    /// Something with parts that carry, if there are any, each one given where it was a tick ago and where it is.
    pub(crate) fn new(id: CarrierId, platforms: impl Iterator<Item = [StandingPlatform; 2]>) -> Option<Self> {
        let platforms: Vec<_> = platforms
            .map(|[before, now]| {
                let rise = now.middle().zip(before.middle());
                now.risen(rise.map_or(0.0, |(now, before)| now.y - before.y))
            })
            .collect();
        (!platforms.is_empty()).then_some(Self { id, platforms })
    }

    /// What it is.
    pub(crate) const fn id(&self) -> CarrierId {
        self.id
    }

    /// The parts of it that carry, each one with the way to name it.
    pub(crate) fn platforms(&self) -> impl Iterator<Item = (Ride, &StandingPlatform)> {
        Ride::over(self.id, &self.platforms)
    }

    /// The highest part that carries a unit at a place, and its height.
    ///
    /// Its feet were at the height `feet` a tick ago, and what it stood on then still carries it.
    pub(crate) fn under(
        &self,
        (unit, ride): (UnitId, Option<Ride>),
        place: Vec3,
        feet: f32,
    ) -> Option<(f32, Ride)> {
        if self.id == CarrierId::Unit(unit) {
            return None;
        }
        Ride::on((self.id, &self.platforms), ride, place, feet)
    }
}
