use capsule_content::definition::borg::combat::PullDefinition;
use glam::Vec3;

use super::Projectile;
use crate::unit::UnitId;

/// Something that pulls the projectiles to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::battle) struct Pull {
    /// The unit that shot it.
    pub(super) owner: UnitId,
    /// Its number among everything that has been shot.
    pub(super) number: u64,
    /// Where it is.
    pub(super) place: Vec3,
    pub(super) definition: PullDefinition,
}

impl Pull {
    /// What pulls now: for each unit, the last thing that it has shot.
    pub(in crate::battle) fn all(projectiles: &[Projectile]) -> Vec<Self> {
        let pulls: Vec<_> = projectiles.iter().filter_map(Projectile::pull).collect();
        let is_last = |pull: &Self| {
            let mut others = pulls.iter();
            !others.any(|other| other.owner == pull.owner && other.number > pull.number)
        };
        pulls.iter().copied().filter(is_last).collect()
    }
}
