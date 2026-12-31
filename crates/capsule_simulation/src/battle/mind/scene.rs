use std::sync::Arc;

use crate::arena::Arena;
use crate::battle::{BattleUnit, Projectile};
use crate::unit::HitReport;

/// The battle as it is when the minds decide.
#[derive(Debug, Clone)]
pub(in crate::battle) struct Scene {
    pub(in crate::battle) arena: Arc<Arena>,
    pub(in crate::battle) units: Vec<BattleUnit>,
    /// Whether losing each unit counts among the marked ones of its team.
    pub(in crate::battle) marks: Vec<bool>,
    pub(in crate::battle) projectiles: Vec<Projectile>,
    /// The hits of the last tick.
    pub(in crate::battle) hits: Vec<HitReport>,
}
