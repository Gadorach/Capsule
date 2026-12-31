use glam::Vec3;

use super::SeenBody;
use crate::arena::Arena;
use crate::battle::{BattleUnit, Projectile};
use crate::contact::ConvexVolume;
use crate::unit::UnitId;

/// The units once they have moved in a tick, for what they have shot.
#[derive(Debug)]
pub(in crate::battle) struct Surroundings {
    pub(super) units: Vec<SeenBody>,
    /// Every unit that holds another one with something it has shot, and this other one.
    holds: Vec<(UnitId, UnitId)>,
    /// What stands in the way: the obstacles of the stage, and what has been shot that is one too.
    obstacles: Vec<ConvexVolume>,
}

impl Surroundings {
    /// The units of a battle, which ones hold which with what they have shot, and what stands in the way.
    pub(in crate::battle) fn new(units: &[BattleUnit], projectiles: &[Projectile], arena: &Arena) -> Self {
        let holds = projectiles.iter().filter(|projectile| !projectile.is_gone());
        let standing = arena.standing().iter().flat_map(|solid| &solid.volumes);
        let shot = projectiles.iter().flat_map(Projectile::obstacle_volumes);
        Self {
            units: units.iter().map(SeenBody::new).collect(),
            holds: holds
                .filter_map(|projectile| Some((projectile.owner, projectile.held_unit()?)))
                .collect(),
            obstacles: standing.cloned().chain(shot).collect(),
        }
    }

    /// Where a straight line first goes into what stands in the way, if it does.
    pub(super) fn obstacle_between(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let entries = self.obstacles.iter().filter_map(|volume| volume.entry(from, to));
        entries.min_by(|first, second| {
            let [first, second] = [first, second].map(|place| place.distance_squared(from));
            first.total_cmp(&second)
        })
    }

    /// Whether one of two units holds the other one.
    pub(super) fn are_linked(&self, first: UnitId, second: UnitId) -> bool {
        self.holds.contains(&(first, second)) || self.holds.contains(&(second, first))
    }
}
