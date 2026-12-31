use std::sync::Arc;

use glam::{Affine3A, Vec2, Vec3, Vec4};

use super::{PictureAnchor, SceneFile, ScenePiece};
use crate::material::{AlphaTest, BlendMode, ColourSource, DepthTest, DrawTurn, Material, TextureLayer};
use crate::mesh::{FaceCulling, JOINTS_PER_VERTEX, Mesh, MeshShapes, Vertex};
use crate::model::Model;
use crate::skeleton::{Joint, Skeleton};
use crate::texture::TextureImage;

const WHOLE_WEIGHT: [f32; JOINTS_PER_VERTEX] = [1.0, 0.0, 0.0, 0.0];
/// Corners of a rectangle, from the top left one, clockwise.
pub(super) const CORNERS: [Vec2; 4] = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
pub(super) const TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];

/// A piece of a flat scene.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FlatPiece {
    /// Width and height.
    pub(crate) size: Vec2,
    /// What is at the origin.
    pub(crate) anchor: PictureAnchor,
    /// Places in the texture of its top left and bottom right corners.
    pub(crate) corners: [Vec2; 2],
    /// Position of its material in the scene.
    pub(crate) material: usize,
}

impl FlatPiece {
    fn mesh(&self, part: usize) -> Mesh {
        let mut joints = [0; JOINTS_PER_VERTEX];
        joints[0] = part as u16;
        let [first, last] = self.corners;
        let origin = self.anchor.share();
        let vertices = CORNERS.map(|corner| Vertex {
            position: ((corner - origin) * self.size * Vec2::new(1.0, -1.0)).extend(0.0),
            normal: Vec3::Z,
            coordinates: first + corner * (last - first),
            colour: Vec4::ONE,
            joints,
            weights: WHOLE_WEIGHT,
        });
        Mesh {
            part,
            joint: part,
            material: self.material,
            culling: FaceCulling::None,
            vertices: vertices.into(),
            indices: TRIANGLES.into(),
            shapes: MeshShapes::default(),
        }
    }
}

/// The material of a flat piece, which no light changes.
pub(crate) fn flat_material(blend: BlendMode, layer: TextureLayer) -> Material {
    Material {
        diffuse: Vec3::ONE,
        ambient: Vec3::ONE,
        specular: Vec3::ZERO,
        alpha: 1.0,
        shininess: 0.0,
        colour_source: ColourSource::Material,
        alpha_source: ColourSource::Material,
        is_lit: false,
        has_specular: false,
        blend,
        turn: DrawTurn::Last,
        alpha_test: AlphaTest::default(),
        depth_test: DepthTest::default(),
        writes_depth: false,
        culling: None,
        layers: vec![layer],
    }
}

/// A scene made of flat pieces.
pub(crate) fn flat_scene(
    pieces: &[FlatPiece],
    materials: Vec<Material>,
    textures: Vec<TextureImage>,
) -> SceneFile {
    let joint = |part| Joint {
        parent: None,
        part,
        translation: Vec3::ZERO,
        rotation: Vec3::ZERO,
        scale: Vec3::ONE,
        inverse_bind: Affine3A::IDENTITY,
    };
    let skeleton = |joints| {
        Arc::new(Skeleton {
            joints,
            slots: Vec::new(),
        })
    };
    let parts = 0..pieces.len();
    let meshes = pieces.iter().enumerate();
    SceneFile {
        model: Model {
            meshes: meshes.map(|(part, piece)| piece.mesh(part)).collect(),
            skeleton: skeleton(parts.clone().map(joint).collect()),
            materials,
            textures,
            part_count: pieces.len(),
            ..Model::default()
        },
        pieces: parts
            .map(|part| ScenePiece {
                first_joint: part,
                skeleton: skeleton(vec![joint(0)]),
                ..ScenePiece::default()
            })
            .collect(),
        camera: None,
    }
}
