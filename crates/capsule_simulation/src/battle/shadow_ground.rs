use glam::Vec3;

use super::{Battle, BattleUnit};
use crate::arena::{Arena, FloorPoint};
use crate::contact::ConvexVolume;
use crate::unit::UnitId;

/// What the shadows of a unit lie on.
#[derive(Debug)]
pub struct ShadowGround<'a> {
    arena: &'a Arena,
    unit: &'a BattleUnit,
    /// The bodies they can lie on, for a unit that is in the air or on one of them.
    bodies: Vec<ConvexVolume>,
}

impl Battle {
    /// What the shadows of a unit lie on.
    #[must_use]
    pub fn shadow_ground(&self, id: UnitId) -> Option<ShadowGround<'_>> {
        let unit = self.unit(id)?;
        let is_on_floor = unit.state().grounded && !unit.state().stands_on_carrier();
        let bodies = if is_on_floor {
            Vec::new()
        } else {
            let least_bulk = self.rules().definition().least_carrying_bulk;
            let units = self.units().filter(|&(other, _)| other != id);
            let units = units.flat_map(|(_, unit)| unit.shaded_volumes(least_bulk));
            let shots = self.projectiles().iter();
            let solids = self.arena.standing().iter();
            units
                .chain(shots.flat_map(|shot| shot.shaded_volumes()))
                .chain(solids.flat_map(|solid| solid.volumes.iter().cloned()))
                .collect()
        };
        Some(ShadowGround {
            arena: &self.arena,
            unit,
            bodies,
        })
    }
}

impl ShadowGround<'_> {
    /// Where the shadow of a part of the unit is, the part being at a place.
    ///
    /// What is not the floor is level there.
    #[must_use]
    pub fn under(&self, place: Vec3) -> FloorPoint {
        let body = &self.unit.profile().borg.body;
        let floor = self.unit.carrier_height().map_or_else(
            || {
                self.arena
                    .floor_at(place.x, place.z, place.y + body.centre_height)
            },
            level,
        );
        let end = place.with_y(floor.height);
        let entries = self.bodies.iter().filter_map(|body| body.entry(place, end));
        let nearest = entries.min_by(|first, second| {
            let gap = |entry: &Vec3| (entry.y - place.y).abs();
            gap(first).total_cmp(&gap(second))
        });
        nearest.map_or(floor, |entry| level(entry.y))
    }
}

/// A place at some height that faces up.
fn level(height: f32) -> FloorPoint {
    FloorPoint {
        height,
        normal: Vec3::Y,
    }
}
