use std::collections::HashMap;

use capsule_content::asset::{AssetReference, ChangedFiles};
use capsule_content::definition::obstacle::ObstacleRules;
use capsule_model::mesh::FaceCulling;
use capsule_render::scene::SceneInstance;
use capsule_simulation::battle::{Battle, Debris, Obstacle};
use glam::Vec3;

use super::Veil;
use crate::battle::loaded_scene::LoadedScene;
use crate::battle::piece_look::PieceLook;
use crate::battle::piece_veil::PieceVeil;
use crate::battle::{BattleViewError, ModelLoader};

/// What shows the obstacles of a battle.
#[derive(Debug, Default)]
pub struct ObstacleView {
    /// The scenes of the obstacles, by the file they come from.
    scenes: HashMap<AssetReference, LoadedScene>,
}

impl ObstacleView {
    /// Loads what shows some obstacles.
    ///
    /// # Errors
    /// Fails when a scene is missing or damaged.
    pub fn load(loader: &ModelLoader, obstacles: &[Obstacle]) -> Result<Self, BattleViewError> {
        let mut scenes = HashMap::new();
        for obstacle in obstacles {
            let scene = &obstacle.definition().scene;
            if !scenes.contains_key(scene) {
                scenes.insert(scene.clone(), loader.load_scene(scene)?);
            }
        }
        Ok(Self { scenes })
    }

    /// Loads the files that have changed again.
    ///
    /// # Errors
    /// Fails when one of them cannot be read.
    pub fn renew(&mut self, loader: &ModelLoader, changed: &ChangedFiles) -> Result<(), BattleViewError> {
        for (asset, scene) in self.scenes.iter_mut().filter(|(asset, _)| changed.has(asset)) {
            *scene = loader.load_scene(asset)?;
        }
        Ok(())
    }

    /// Everything a camera sees of them, `share` of a tick after the previous one.
    pub fn instances<'a>(
        &'a self,
        battle: &'a Battle,
        veil: &'a Veil,
        share: f32,
    ) -> impl Iterator<Item = SceneInstance<'a>> + 'a {
        let rules = &battle.rules().definition().obstacles;
        let obstacles = battle.obstacles().iter().enumerate();
        let obstacles = obstacles.flat_map(move |(index, obstacle)| {
            let opacity = veil.obstacle(index);
            [
                self.obstacle(obstacle, (rules, opacity), share),
                self.base(obstacle),
            ]
        });
        let debris = battle.debris().iter();
        let debris = debris.map(move |debris| self.debris(battle, debris, share));
        obstacles.chain(debris).flatten()
    }

    fn obstacle(
        &self,
        obstacle: &Obstacle,
        (rules, opacity): (&ObstacleRules, Option<f32>),
        share: f32,
    ) -> Option<SceneInstance<'_>> {
        let definition = obstacle.definition();
        let is_hit = obstacle
            .ticks_since_hit()
            .is_some_and(|ticks| ticks < rules.flash_ticks);
        let look = PieceLook {
            glow: if is_hit { rules.flash.into() } else { Vec3::ZERO },
            veil: opacity.map_or(PieceVeil::Nothing, |opacity| PieceVeil::Silhouette {
                opacity,
                culling: definition.shows_both_sides.then_some(FaceCulling::None),
            }),
            ..PieceLook::at(obstacle.placement(share))
        };
        let scene = self.scenes.get(&definition.scene)?;
        obstacle
            .is_there()
            .then(|| scene.piece(definition.piece, &look))?
    }

    fn base(&self, obstacle: &Obstacle) -> Option<SceneInstance<'_>> {
        let definition = obstacle.definition();
        let look = PieceLook::at(obstacle.base_placement()?);
        self.scenes.get(&definition.scene)?.piece(definition.base?, &look)
    }

    fn debris(&self, battle: &Battle, debris: &Debris, share: f32) -> Option<SceneInstance<'_>> {
        let scene = &battle.obstacles().get(debris.obstacle)?.definition().scene;
        let blinking_opacity = battle.rules().definition().obstacles.debris.blinking_opacity;
        let look = PieceLook {
            veil: if debris.is_blinking() {
                PieceVeil::SeenThrough(blinking_opacity)
            } else {
                PieceVeil::Nothing
            },
            ..PieceLook::at(debris.placement(share))
        };
        self.scenes.get(scene)?.piece(debris.piece, &look)
    }
}
