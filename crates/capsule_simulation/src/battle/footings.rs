use glam::Vec3;

use super::BattleUnit;
use super::projectile::Projectile;
use crate::arena::{Arena, Foot, StandingPlatform};
use crate::unit::{Carrier, CarrierId, Ride, UnitId};

/// Everything that can carry what has been shot.
pub(super) struct Footings<'a> {
    pub(super) arena: &'a Arena,
    pub(super) units: &'a [BattleUnit],
    /// Bulk from which a unit that carries only while it is large does.
    pub(super) least_bulk: f32,
}

impl Footings<'_> {
    /// Sets down on what can carry it what has a foot and has moved since it was at a place of `placed`.
    ///
    /// Without any place, everything that has a foot is, and what nothing holds any more stands on nothing.
    pub(super) fn set_down(&self, shots: &mut [Projectile], placed: Option<&[Vec3]>) {
        for index in 0..shots.len() {
            let Some(foot) = shots[index].foot() else {
                continue;
            };
            let is_free = placed.is_none_or(|placed| {
                shots[index].support.is_none() && shots[index].position != placed[index]
            });
            if is_free {
                let support = self.under(shots, index, &foot);
                let shot = &mut shots[index];
                shot.support = support.map(|(_, support)| support);
                shot.position.y += support.map_or(0.0, |(height, _)| height - foot.centre.y);
            }
        }
    }

    /// The highest part of something else that holds the foot of a shot, with its height.
    fn under(&self, shots: &[Projectile], index: usize, foot: &Foot) -> Option<(f32, Ride)> {
        let held = shots[index].support;
        let hold = |(ride, platform): (Ride, &StandingPlatform)| {
            let height = platform.height_holding(foot, held == Some(ride));
            height.map(|height| (height, ride))
        };
        let solids = self.arena.standing().iter();
        let solids = solids.flat_map(|solid| Ride::over(CarrierId::Solid(solid.number), &solid.platforms));
        let carriers: Vec<_> = self.carriers(shots, shots[index].number).collect();
        let carriers = carriers.iter().flat_map(Carrier::platforms);
        solids
            .filter_map(&hold)
            .chain(carriers.filter_map(&hold))
            .max_by(|(first, _), (second, _)| first.total_cmp(second))
    }

    /// The units and the other shots that carry.
    fn carriers(&self, shots: &[Projectile], number: u64) -> impl Iterator<Item = Carrier> {
        let units = self.units.iter().enumerate();
        let units = units.filter_map(|(index, unit)| unit.carrier(UnitId(index), self.least_bulk));
        let shots = shots.iter().filter_map(Projectile::carrier);
        units.chain(shots.filter(move |carrier| carrier.id() != CarrierId::Shot(number)))
    }
}
