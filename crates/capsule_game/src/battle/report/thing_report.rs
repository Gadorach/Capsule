use capsule_simulation::battle::Projectile;
use serde::Serialize;

/// Something that a unit has shot and that another one aims at, as a screen over the battle knows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThingReport {
    /// Its number among everything that has been shot.
    pub number: u64,
    /// Its team.
    pub team: usize,
    /// Hit points left, none when nothing can destroy it.
    pub health: f32,
    /// Hit points it starts with.
    pub maximum_health: f32,
}

impl From<&Projectile> for ThingReport {
    fn from(thing: &Projectile) -> Self {
        let definition = thing.definition();
        Self {
            number: thing.number,
            team: thing.team(),
            health: thing.health().unwrap_or_default(),
            maximum_health: definition
                .and_then(|definition| definition.health)
                .unwrap_or_default(),
        }
    }
}
