use std::sync::Arc;

use glam::Vec3;

use super::{Leaving, Projectile};
use crate::unit::{Struck, UnitId, UnitProfile};

/// Something a projectile has left behind, until it appears.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Legacy {
    pub(in crate::battle) what: Leaving,
    /// Ticks before it appears.
    pub(in crate::battle) wait: u32,
    /// The unit that shot the projectile.
    pub(in crate::battle) owner: UnitId,
    pub(in crate::battle) team: usize,
    /// The borg the projectile belongs to.
    pub(in crate::battle) profile: Arc<UnitProfile>,
    /// What the projectile followed.
    pub(in crate::battle) target: Option<Struck>,
    /// Where the projectile was.
    pub(in crate::battle) origin: Vec3,
}

impl Legacy {
    /// What a projectile leaves, which waits for some ticks.
    pub(super) fn new(projectile: &Projectile, what: Leaving, wait: u32) -> Self {
        Self {
            what,
            wait,
            owner: projectile.owner,
            team: projectile.team(),
            profile: Arc::clone(projectile.profile()),
            target: projectile.target,
            origin: projectile.position,
        }
    }
}
