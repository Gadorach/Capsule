use glam::Vec3;

use crate::unit::UnitId;

/// The first unit that a projectile has struck, which it can stay with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::battle) struct ProjectileHost {
    pub(in crate::battle) unit: UnitId,
    /// Whether it still fights, and the others have not just stood still for it.
    pub(in crate::battle) is_there: bool,
    /// Whether it is in the team of the projectile.
    pub(in crate::battle) is_ally: bool,
    /// Place of its feet.
    pub(in crate::battle) position: Vec3,
    /// Height of its body.
    pub(in crate::battle) height: f32,
    /// What it aims at.
    pub(in crate::battle) aim_point: Vec3,
}
