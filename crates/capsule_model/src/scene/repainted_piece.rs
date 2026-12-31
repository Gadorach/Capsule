use std::collections::BTreeMap;
use std::sync::Arc;

use super::{PieceAnimation, SceneFile, ScenePiece};
use crate::mesh::{Mesh, MeshShapes};
use crate::model::Model;
use crate::skeleton::{Joint, Skeleton};
use crate::texture::TextureImage;

impl SceneFile {
    /// The first surface of a piece, or nothing when the piece does not exist or has none.
    #[must_use]
    pub fn surface_of(&self, piece: usize) -> Option<&Mesh> {
        self.model.meshes.iter().find(|mesh| mesh.part == piece)
    }

    /// Position among the pictures of the file of the one on a piece, or nothing when it shows none.
    #[must_use]
    pub fn picture_position(&self, piece: usize) -> Option<usize> {
        let material = self.model.materials.get(self.surface_of(piece)?.material)?;
        Some(material.layers.first()?.texture)
    }

    /// The picture on a piece, or nothing when the piece does not exist or shows none.
    #[must_use]
    pub fn picture_of(&self, piece: usize) -> Option<&TextureImage> {
        self.model.textures.get(self.picture_position(piece)?)
    }

    /// A scene whose only piece is one of this scene, all its textures being replaced by a picture.
    ///
    /// Its movements only move its joints.
    #[must_use]
    pub fn repainted_piece(&self, piece: usize, picture: TextureImage) -> Option<Self> {
        let kept = self.pieces.get(piece)?;
        let meshes = self.model.meshes.iter().filter(|mesh| mesh.part == piece);
        let meshes = meshes.map(|mesh| alone(mesh, kept.first_joint)).collect();
        let mut materials = self.model.materials.clone();
        for layer in materials.iter_mut().flat_map(|material| &mut material.layers) {
            layer.texture = 0;
        }
        let joints = kept.skeleton.joints.iter();
        let joints = joints.map(|joint| Joint {
            part: 0,
            ..joint.clone()
        });
        let still = |movement: &PieceAnimation| PieceAnimation {
            materials: Vec::new(),
            shapes: BTreeMap::new(),
            ..movement.clone()
        };
        Some(Self {
            model: Model {
                skeleton: Arc::new(Skeleton {
                    joints: joints.collect(),
                    slots: kept.skeleton.slots.clone(),
                }),
                meshes,
                materials,
                textures: vec![picture],
                part_count: 1,
                ..Model::default()
            },
            pieces: vec![ScenePiece {
                first_joint: 0,
                animations: kept.animations.iter().map(still).collect(),
                ..kept.clone()
            }],
            camera: None,
        })
    }
}

/// A mesh once its piece is the only one of its model.
fn alone(mesh: &Mesh, first_joint: usize) -> Mesh {
    let mut mesh = Mesh {
        part: 0,
        joint: mesh.joint - first_joint,
        shapes: MeshShapes::default(),
        ..mesh.clone()
    };
    let removed = first_joint as u16;
    for joint in mesh.vertices.iter_mut().flat_map(|vertex| &mut vertex.joints) {
        *joint = joint.saturating_sub(removed);
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::PictureFile;

    fn picture(width: u32) -> TextureImage {
        TextureImage::new(width, 4, Vec::new())
    }

    #[test]
    fn a_piece_shows_another_picture() {
        let scene = SceneFile::from_pictures(PictureFile {
            pictures: vec![picture(8), picture(16)],
        });
        assert_eq!(scene.picture_of(1), Some(&picture(16)));
        assert_eq!(scene.picture_of(2), None);
        let repainted = scene.repainted_piece(1, picture(32)).expect("the piece exists");
        assert_eq!(repainted.picture_of(0), Some(&picture(32)));
        assert_eq!(repainted.model.meshes.len(), 1);
        assert_eq!(repainted.model.meshes[0].joint, 0);
        assert_eq!(repainted.model.meshes[0].vertices[2].joints, [0; 4]);
        assert_eq!(repainted.model.skeleton.joints.len(), 1);
        assert_eq!(scene.repainted_piece(2, picture(32)), None);
    }
}
