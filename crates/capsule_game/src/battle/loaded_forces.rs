use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use capsule_content::asset::{AssetReference, ChangedFiles, PictureReference};
use capsule_content::definition::common::DefinitionId;
use capsule_render::scene::SceneInstance;
use capsule_simulation::battle::{BattleUnit, ShownPiece};
use capsule_simulation::unit::UnitProfile;

use super::loaded_model::LoadedModel;
use super::loaded_scene::LoadedScene;
use super::piece_look::PieceLook;
use super::{BattleViewError, ModelLoader};

/// Every borg of a battle, ready to be played and shown.
#[derive(Debug)]
pub struct LoadedForces {
    /// What the units of each borg share.
    pub profiles: BTreeMap<DefinitionId, Arc<UnitProfile>>,
    /// Every model, by the file it comes from.
    pub models: HashMap<AssetReference, Arc<LoadedModel>>,
    /// Every scene the projectiles and the effects are pieces of, by the file it comes from.
    pub scenes: HashMap<AssetReference, Arc<LoadedScene>>,
}

impl LoadedForces {
    /// Loads the files that have changed again.
    ///
    /// # Errors
    /// Fails when one of them cannot be read.
    pub fn renew(&mut self, loader: &ModelLoader, changed: &ChangedFiles) -> Result<(), BattleViewError> {
        for (asset, scene) in self.scenes.iter_mut().filter(|(asset, _)| changed.has(asset)) {
            *scene = Arc::new(loader.load_scene(asset)?);
            // The units keep the joints they came with until the next battle.
            if let Some(model) = self.models.get_mut(asset)
                && scene.scene.model.skeleton == model.model().skeleton
            {
                *model = Arc::new(LoadedModel::new(Arc::clone(scene)));
            }
        }
        Ok(())
    }

    /// The model of a unit.
    pub fn model(&self, unit: &BattleUnit) -> Option<&Arc<LoadedModel>> {
        let appearance = unit.profile().borg.appearances.get(&unit.spawn().colour)?;
        self.models.get(appearance)
    }

    /// The piece that shows a projectile of a unit, placed in the world.
    pub fn projectile_piece(
        &self,
        shown: &ShownPiece<'_>,
        owner: Option<&BattleUnit>,
        look: &PieceLook,
    ) -> Option<SceneInstance<'_>> {
        let own_scene = || {
            let owner = owner?;
            owner.profile().borg.appearances.get(&owner.spawn().colour)
        };
        let scene = shown.piece.scene.as_ref().or_else(own_scene)?;
        self.scenes.get(scene)?.piece(shown.index, look)
    }

    /// The piece a picture shows, placed in the world.
    pub fn piece(&self, picture: &PictureReference, look: &PieceLook) -> Option<SceneInstance<'_>> {
        self.scenes.get(&picture.scene)?.piece(picture.piece, look)
    }
}
