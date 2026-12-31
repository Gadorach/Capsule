use capsule_content::asset::AssetReference;
use capsule_content::definition::effect::PicturePart;
use capsule_content::definition::trail::TrailPicture;
use capsule_content::library::ContentLibrary;
use capsule_model::scene::{PictureAnchor, PictureArea, SceneFile};
use capsule_render::model::ModelStore;

use super::BattleViewError;
use super::loaded_scene::LoadedScene;

/// Reads models and stores them in the graphics card.
#[derive(Debug, Clone, Copy)]
pub struct ModelLoader<'a> {
    /// Where the models and their colours are.
    pub library: &'a ContentLibrary,
    /// What stores them.
    pub models: &'a ModelStore,
}

impl ModelLoader<'_> {
    pub(super) fn load_scene(&self, asset: &AssetReference) -> Result<LoadedScene, BattleViewError> {
        Ok(self.stored(self.decode_scene(asset)?))
    }

    /// Loads one part of a picture as a flat piece around the origin, a pixel being as large as a unit.
    pub(super) fn load_part(
        &self,
        asset: &AssetReference,
        part: PicturePart,
    ) -> Result<LoadedScene, BattleViewError> {
        let area = PictureArea {
            corner: part.corner.into(),
            size: part.size.into(),
        };
        let scene = self
            .decode_scene(asset)?
            .picture_area(0, area, PictureAnchor::Middle);
        let scene = scene.ok_or_else(|| BattleViewError::MissingPart {
            asset: Box::new(asset.clone()),
            part,
        })?;
        Ok(self.stored(scene))
    }

    /// Loads the ribbon of the trails that a picture shows.
    pub(super) fn load_ribbon(&self, trail: &TrailPicture) -> Result<LoadedScene, BattleViewError> {
        let picture = &trail.picture;
        let scene = self.decode_scene(&picture.scene)?;
        let image = scene.picture_of(picture.piece);
        let image = image.ok_or_else(|| BattleViewError::MissingPicture {
            picture: picture.clone(),
        })?;
        Ok(self.stored(trail.ribbon(image)))
    }

    /// Makes the ribbon of the trails without picture.
    pub(super) fn plain_ribbon(&self) -> LoadedScene {
        self.stored(SceneFile::plain_ribbon())
    }

    fn decode_scene(&self, asset: &AssetReference) -> Result<SceneFile, BattleViewError> {
        Ok(self.library.model(asset)?)
    }

    /// Stores a scene, whose images are then only in the graphics card.
    fn stored(&self, mut scene: SceneFile) -> LoadedScene {
        let resource = self.models.store(&scene.model);
        scene.model.textures = Vec::new();
        LoadedScene { scene, resource }
    }
}
