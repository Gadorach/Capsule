//! Models the tests start from.

use std::sync::Arc;

use capsule_model::material::Material;
use capsule_model::mesh::{Mesh, Vertex};
use capsule_model::model::Model;
use capsule_model::scene::{SceneFile, ScenePiece};
use capsule_model::skeleton::{Joint, Skeleton};
use glam::{Affine3A, Vec2, Vec3, Vec4};

use super::ModelDocument;

/// A model with two parts of two joints each, whose second joint is 1 above the first one.
///
/// The first part has two surfaces of two triangles that share an edge, and the second part has one like the first.
pub fn two_parts() -> ModelDocument {
    let joints = |part: usize| {
        let first = Joint {
            parent: None,
            part,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let second = Joint {
            parent: Some(0),
            translation: Vec3::Y,
            inverse_bind: Affine3A::from_translation(Vec3::NEG_Y),
            ..first.clone()
        };
        [first, second]
    };
    let pieces = [0, 1].map(|part| ScenePiece {
        first_joint: part * 2,
        skeleton: Arc::new(Skeleton {
            joints: joints(part).into(),
            slots: vec![0, 1],
        }),
        ..ScenePiece::default()
    });
    let whole = Skeleton {
        joints: [0, 1].into_iter().flat_map(joints).collect(),
        slots: vec![0, 1],
    };
    let surfaces = [(0, 0.0), (0, 1.0), (1, 0.0)];
    let meshes = surfaces.map(|(part, left)| square(part, left));
    ModelDocument::open(
        SceneFile {
            model: Model {
                skeleton: Arc::new(whole),
                meshes: meshes.into(),
                materials: vec![Material::default()],
                ..Model::default()
            },
            pieces: pieces.into(),
            camera: None,
        },
        Vec::new(),
    )
}

/// A square of 1 by 1 that looks at Z, carried by the second joint of a part.
fn square(part: usize, left: f32) -> Mesh {
    let joint = part * 2 + 1;
    let corners = [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X];
    let vertices = corners.map(|corner| Vertex {
        position: (corner + Vec2::X * left).extend(0.0),
        normal: Vec3::Z,
        coordinates: corner,
        colour: Vec4::ONE,
        joints: [u16::try_from(joint).unwrap_or_default(); _],
        weights: [1.0, 0.0, 0.0, 0.0],
    });
    Mesh {
        part,
        joint,
        material: 0,
        vertices: vertices.into(),
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Mesh::default()
    }
}
