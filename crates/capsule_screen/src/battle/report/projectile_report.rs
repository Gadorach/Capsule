use capsule_simulation::battle::Projectile;
use serde::Serialize;

/// Something that flies in a battle.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectileReport {
    /// Position in the list of the unit that shot it.
    pub owner: usize,
    /// Position in the list of the unit it was shot at.
    pub target: Option<usize>,
    /// Where it is.
    pub place: [f32; 3],
    /// Direction it goes in.
    pub way: [f32; 3],
}

impl From<&Projectile> for ProjectileReport {
    fn from(projectile: &Projectile) -> Self {
        Self {
            owner: projectile.owner.index(),
            target: projectile.target().map(|target| target.index()),
            place: projectile.position.to_array(),
            way: projectile.direction.to_array(),
        }
    }
}
