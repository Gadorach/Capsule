use std::collections::BTreeSet;

use super::{LayerAnimation, SceneCamera, ScenePiece};
use crate::material::{Dye, Dyeable, TextureLayer, TexturePlacement};
use crate::model::{Model, Repaintable};

/// The pieces of a screen or of an event, with their camera.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SceneFile {
    /// Surfaces of every piece, each being a part of the model.
    pub model: Model,
    /// The pieces, in the order of the parts of the model.
    pub pieces: Vec<ScenePiece>,
    /// The camera.
    pub camera: Option<SceneCamera>,
}

impl SceneFile {
    /// Positions of the pictures that a piece shows, during its movements too.
    #[must_use]
    pub fn pictures_of(&self, piece: usize) -> BTreeSet<usize> {
        let meshes = self.model.meshes.iter().filter(|mesh| mesh.part == piece);
        let materials: BTreeSet<_> = meshes.map(|mesh| mesh.material).collect();
        let still = materials
            .iter()
            .filter_map(|material| self.model.materials.get(*material));
        let still = still
            .flat_map(|material| &material.layers)
            .map(|layer| layer.texture);
        let movements = self
            .pieces
            .get(piece)
            .into_iter()
            .flat_map(|piece| &piece.animations);
        let changes = movements.flat_map(|movement| &movement.materials);
        let changes = changes.filter(|change| materials.contains(&change.material));
        let shown = changes
            .flat_map(|change| &change.layers)
            .flat_map(|layer| &layer.image.keys);
        still.chain(shown.map(|key| key.value as usize)).collect()
    }

    /// How a texture of a material is placed when it does not move, `layer` being what it is now.
    ///
    /// For a material that is a copy of one of the file, this is the one to give.
    #[must_use]
    pub fn placement_at_rest(
        &self,
        material: usize,
        number: usize,
        layer: &TextureLayer,
    ) -> TexturePlacement {
        let movements = self.pieces.iter().flat_map(|piece| &piece.animations);
        LayerAnimation::placement_at_rest(movements, material, number, layer)
    }
}

impl Repaintable for SceneFile {
    fn painted(&mut self) -> &mut Model {
        &mut self.model
    }
}

impl Dyeable for SceneFile {
    fn dye(&mut self, dyes: &[Dye]) {
        for movement in self.pieces.iter_mut().flat_map(|piece| &mut piece.animations) {
            movement.dye(&self.model.materials, dyes);
        }
        self.model.dye(dyes);
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::*;
    use crate::animation::{Interpolation, Keyframe, Track};
    use crate::material::TexturePlacement;
    use crate::scene::{LayerAnimation, MaterialAnimation, PieceAnimation};
    use crate::texture::{PictureFile, TextureImage};

    #[test]
    fn a_piece_has_the_pictures_of_its_surfaces_and_of_its_movements() {
        let pictures = vec![TextureImage::new(8, 4, Vec::new()); 4];
        let mut scene = SceneFile::from_pictures(PictureFile { pictures });
        assert_eq!(scene.pictures_of(1), [1].into());
        let rest = TexturePlacement {
            translation: Vec2::ZERO,
            scale: Vec2::ONE,
            rotation: 0.0,
            repeat: Vec2::ONE,
            is_mirrored_down: false,
        };
        let shows = |material, picture: f32| {
            let layer = LayerAnimation {
                image: Track {
                    keys: vec![Keyframe {
                        frame: 0.0,
                        value: picture,
                        arriving: 0.0,
                        leaving: 0.0,
                        interpolation: Interpolation::Hold,
                    }],
                },
                ..LayerAnimation::still(0, rest)
            };
            MaterialAnimation {
                material,
                layers: vec![layer],
                ..MaterialAnimation::default()
            }
        };
        scene.pieces[1].animations = vec![PieceAnimation {
            materials: vec![shows(1, 3.0), shows(0, 2.0)],
            ..PieceAnimation::default()
        }];
        assert_eq!(scene.pictures_of(1), [1, 3].into());
        assert_eq!(scene.pictures_of(9), [].into());
    }
}
