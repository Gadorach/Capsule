use std::sync::Arc;

use rhai::{Engine, INT};

use super::scene::Scene;
use crate::battle::Projectile;
use crate::unit::Aimable;

/// Something a unit has shot and that the others can aim at, now or later, as the minds see it.
#[derive(Debug, Clone)]
pub(super) struct SeenThing {
    scene: Arc<Scene>,
    index: usize,
    aimable: Aimable,
}

impl SeenThing {
    /// Everything that can be aimed at besides the units, now or later.
    pub(super) fn all(scene: &Arc<Scene>) -> impl Iterator<Item = Self> {
        let projectiles = scene.projectiles.iter().enumerate();
        projectiles.filter_map(|(index, projectile)| {
            Some(Self {
                scene: Arc::clone(scene),
                index,
                aimable: projectile.mark()?,
            })
        })
    }

    /// The one with a number, as long as it is there.
    pub(super) fn with_number(scene: &Arc<Scene>, number: u64) -> Option<Self> {
        Self::all(scene).find(|thing| thing.projectile().number == number)
    }

    fn projectile(&self) -> &Projectile {
        &self.scene.projectiles[self.index]
    }

    /// Its identifier, which is never the one of a unit.
    fn id(&self) -> INT {
        INT::try_from(self.projectile().number).map_or(INT::MIN, |number| -1 - number)
    }

    /// Lets the scripts read these things.
    pub(super) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("SeenThing")
            .register_get("id", |thing: &mut Self| thing.id())
            .register_get("name", |thing: &mut Self| thing.projectile().name.clone())
            .register_get("team", |thing: &mut Self| thing.projectile().team() as INT)
            .register_get("owner", |thing: &mut Self| thing.projectile().owner.0 as INT)
            .register_get("position", |thing: &mut Self| thing.aimable.place)
            .register_get("target_point", |thing: &mut Self| thing.aimable.centre)
            .register_get("is_targetable", |thing: &mut Self| {
                thing.projectile().aimable().is_some()
            });
    }
}
