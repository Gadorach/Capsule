use std::sync::Arc;

use glam::Vec3;
use rhai::{Dynamic, Engine, INT};

use super::scene::Scene;
use crate::battle::Projectile;

/// Something a unit has shot, as the minds see it.
#[derive(Debug, Clone)]
pub(super) struct SeenShot {
    scene: Arc<Scene>,
    index: usize,
}

impl SeenShot {
    /// Everything that can strike.
    pub(super) fn all(scene: &Arc<Scene>) -> impl Iterator<Item = Self> {
        let projectiles = scene.projectiles.iter().enumerate();
        projectiles
            .filter(|(_, projectile)| projectile.can_strike())
            .map(|(index, _)| Self {
                scene: Arc::clone(scene),
                index,
            })
    }

    fn projectile(&self) -> &Projectile {
        &self.scene.projectiles[self.index]
    }

    /// Lets the scripts read the shots.
    pub(super) fn register(engine: &mut Engine) {
        engine
            .register_type_with_name::<Self>("Shot")
            .register_get("team", |shot: &mut Self| shot.projectile().team() as INT)
            .register_get("owner", |shot: &mut Self| shot.projectile().owner.0 as INT)
            .register_get("target", |shot: &mut Self| {
                let target = shot.projectile().target();
                target.map_or(Dynamic::UNIT, |target| (target.0 as INT).into())
            })
            .register_get("position", |shot: &mut Self| -> Vec3 {
                shot.projectile().position
            })
            .register_get("previous", |shot: &mut Self| -> Vec3 {
                shot.projectile().previous
            });
    }
}
