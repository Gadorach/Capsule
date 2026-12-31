use std::sync::Arc;

use capsule_content::definition::shadow::ShadowRules;
use capsule_render::scene::{CameraView, SceneInstance};
use capsule_simulation::battle::{Battle, ShownEffect, Viewer};

use super::BattlePictures;
use crate::battle::loaded_forces::LoadedForces;
use crate::battle::loaded_scene::LoadedScene;
use crate::battle::piece_look::PieceLook;
use crate::battle::shadow::PosedShadow;

/// Draws what is only seen in a battle.
#[derive(Debug, Clone, Copy)]
pub struct EffectPainter<'a> {
    /// The battle.
    pub battle: &'a Battle,
    /// The scenes with the pieces of the effects.
    pub forces: &'a LoadedForces,
    /// The effects and the shadows that are parts of pictures.
    pub pictures: &'a BattlePictures,
}

impl<'a> EffectPainter<'a> {
    /// Every effect of the battle as a camera sees it, `share` of a tick after the previous one.
    pub fn effects(self, camera: &CameraView, share: f32) -> impl Iterator<Item = SceneInstance<'a>> {
        let viewer = Viewer {
            eye: camera.eye,
            height: camera.view().row(1).truncate(),
        };
        let effects = self.battle.effects().iter();
        let effects = effects.filter_map(move |effect| Some((effect, self.scene(effect)?)));
        effects.flat_map(move |(effect, scene)| {
            let sights = effect.sights(viewer, share).into_iter();
            sights.filter_map(move |sight| {
                scene.piece(
                    sight.piece,
                    &PieceLook {
                        frame: sight.frame,
                        opacity: sight.opacity,
                        ..PieceLook::at(sight.placement)
                    },
                )
            })
        })
    }

    /// A shadow on the floor.
    pub fn shadow(self, shadow: &PosedShadow) -> Option<SceneInstance<'a>> {
        let ShadowRules { shapes, .. } = &self.battle.rules().definition().shadows;
        let shape = shapes.get(&shadow.shape)?;
        self.pictures.shadows.get(&shadow.shape)?.piece(
            0,
            &PieceLook {
                opacity: shadow.opacity,
                ..PieceLook::at(shadow.placement(shape))
            },
        )
    }

    /// The scene an effect takes its pieces from.
    fn scene(self, effect: &ShownEffect) -> Option<&'a LoadedScene> {
        if let Some(picture) = self.pictures.effects.get(&effect.id) {
            return Some(picture);
        }
        let own_scene = || {
            let maker = self.battle.unit(effect.maker)?;
            maker.profile().borg.appearances.get(&maker.spawn().colour)
        };
        let scene = effect.definition().scene.as_ref().or_else(own_scene)?;
        self.forces.scenes.get(scene).map(Arc::as_ref)
    }
}
