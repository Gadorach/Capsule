use std::collections::BTreeSet;

use super::archive::ArchiveBuilder;
use super::fbx::FbxBuilder;
use super::gltf::GltfBuilder;
use super::{ExportError, NamedMovement, SceneFormat, SceneNames};
use crate::animation::FRAMES_PER_SECOND;
use crate::scene::SceneFile;

/// A scene to write, with the names of all that it has.
#[derive(Debug, Clone, Copy)]
pub struct SceneExport<'a> {
    /// The scene.
    pub scene: &'a SceneFile,
    /// The names of what it is made of.
    pub names: &'a SceneNames,
    /// The movements of its pieces.
    pub movements: &'a [NamedMovement<'a>],
    /// Joints that nothing uses and that are not written, by their positions in the whole skeleton.
    pub left_out: &'a BTreeSet<usize>,
}

impl SceneExport<'_> {
    /// Writes the scene as a file in one piece.
    ///
    /// # Errors
    /// Fails when an image or the scene is too large for the format.
    pub fn write(&self, format: SceneFormat) -> Result<Vec<u8>, ExportError> {
        match format {
            SceneFormat::Glb => {
                let mut builder = GltfBuilder::default();
                builder.add_joints(self);
                builder.add_materials(self)?;
                builder.add_surfaces(self);
                builder.add_movements(self);
                builder.finish()
            }
            SceneFormat::Fbx => {
                let lengths = self.movements.iter().map(|movement| movement.animation.length);
                let mut builder = FbxBuilder::new(lengths.fold(0.0, f32::max) / FRAMES_PER_SECOND);
                builder.add_joints(self);
                builder.add_materials(self)?;
                builder.add_surfaces(self);
                builder.add_movements(self);
                builder.finish()
            }
            SceneFormat::Arc => ArchiveBuilder::default().write(self),
        }
    }
}

/// The name of one of the things of a scene, if it has any.
pub(super) fn name_of(names: &[String], position: usize) -> Option<String> {
    names.get(position).filter(|name| !name.is_empty()).cloned()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use glam::{Affine2, Affine3A, Quat, Vec2, Vec3, Vec4};

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe, Track};
    use crate::material::{Material, TextureLayer};
    use crate::mesh::{FaceCulling, Mesh, MeshShapes, Vertex};
    use crate::model::Model;
    use crate::scene::{PieceAnimation, ScenePiece};
    use crate::skeleton::{Joint, Skeleton};
    use crate::source::{Decode, SourceFile};
    use crate::texture::{TextureImage, TextureWrap};

    const TURN: Vec3 = Vec3::new(0.3, -0.2, 0.9);

    fn joints() -> Vec<Joint> {
        let place = |translation, rotation| Joint::transform(translation, rotation, Vec3::ONE);
        let first = place(Vec3::X, TURN);
        let second = first * place(Vec3::Y * 2.0, Vec3::ZERO);
        let joint = |parent, translation, rotation, rest: Affine3A| Joint {
            parent,
            part: 0,
            translation,
            rotation,
            scale: Vec3::ONE,
            inverse_bind: rest.inverse(),
        };
        vec![
            joint(None, Vec3::X, TURN, first),
            joint(Some(0), Vec3::Y * 2.0, Vec3::ZERO, second),
            Joint {
                part: 1,
                ..joint(None, Vec3::Z, Vec3::ZERO, place(Vec3::Z, Vec3::ZERO))
            },
        ]
    }

    fn surface(part: usize, joint: usize) -> Mesh {
        let corner = |x: f32, y: f32| Vertex {
            position: Vec3::new(x, y, 0.5),
            normal: Vec3::Z,
            coordinates: Vec2::new(x, y),
            colour: Vec4::ONE,
            joints: [joint as u16, 0, 0, 0],
            weights: [1.0, 0.0, 0.0, 0.0],
        };
        Mesh {
            part,
            joint,
            material: 0,
            culling: FaceCulling::Back,
            vertices: vec![corner(0.0, 0.0), corner(0.0, 1.0), corner(1.0, 0.0)],
            indices: vec![0, 1, 2],
            shapes: MeshShapes::default(),
        }
    }

    fn scene() -> SceneFile {
        let joints = joints();
        let piece = |first_joint: usize, joints: Vec<Joint>| ScenePiece {
            first_joint,
            skeleton: Arc::new(Skeleton {
                slots: (0..joints.len()).collect(),
                joints,
            }),
            ..ScenePiece::default()
        };
        let layer = TextureLayer {
            wrap: [TextureWrap::Clamp, TextureWrap::Repeat],
            placement: Affine2::from_scale_angle_translation(Vec2::splat(2.0), 0.5, Vec2::new(0.25, 0.0)),
            ..TextureLayer::showing(0)
        };
        SceneFile {
            pieces: vec![piece(0, joints[..2].to_vec()), piece(2, joints[2..].to_vec())],
            model: Model {
                part_count: 2,
                skeleton: Arc::new(Skeleton {
                    slots: vec![0, 1, 2],
                    joints,
                }),
                meshes: vec![surface(0, 1), surface(1, 2)],
                materials: vec![Material {
                    diffuse: Vec3::new(0.2, 0.6, 1.0),
                    layers: vec![layer],
                    ..Material::default()
                }],
                textures: vec![TextureImage::new(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128])],
                ..Model::default()
            },
            camera: None,
        }
    }

    #[test]
    fn a_scene_that_is_written_is_read_again() {
        let scene = scene();
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation: Interpolation::Linear,
        };
        let mut tracks = JointTracks::default();
        tracks.translation.axes[0].keys = vec![key(0.0, 0.0), key(10.0, 5.0)];
        tracks.rotation.axes[2] = Track {
            keys: vec![key(0.0, 0.0), key(10.0, 1.0)],
        };
        let movement = PieceAnimation {
            length: 10.0,
            joints: BTreeMap::from([(1, tracks)]),
            ..PieceAnimation::default()
        };
        let names = SceneNames {
            joints: ["hips", "neck", "sword"].map(str::to_owned).to_vec(),
            ..SceneNames::default()
        };
        let export = SceneExport {
            scene: &scene,
            names: &names,
            movements: &[NamedMovement {
                name: "nod".to_owned(),
                piece: 0,
                animation: &movement,
            }],
            left_out: &BTreeSet::new(),
        };
        for format in [SceneFormat::Glb, SceneFormat::Fbx, SceneFormat::Arc] {
            let file = export.write(format).expect("a file");
            let read = SceneFile::decode(&SourceFile::alone(&file)).expect("a valid file");
            assert_same(&read, &scene, format);
            let nod = &read.pieces[0].animations[0];
            assert!((nod.length - 10.0).abs() < 1e-3);
            let place = nod.joints[&1].translation.sample(5.0, Vec3::Y * 2.0);
            assert!(place.abs_diff_eq(Vec3::new(2.5, 2.0, 0.0), 1e-3), "{place}");
            let turn = Joint::rotation(nod.joints[&1].rotation.sample(5.0, Vec3::ZERO));
            assert!(turn.angle_between(Quat::from_rotation_z(0.5)) < 1e-2);
        }
    }

    fn assert_same(read: &SceneFile, scene: &SceneFile, format: SceneFormat) {
        assert_eq!(read.pieces.len(), 2);
        assert_eq!(read.model.textures, scene.model.textures);
        let joints = read.model.skeleton.joints.iter();
        for (read, own) in joints.zip(&scene.model.skeleton.joints) {
            assert_eq!((read.parent, read.part), (own.parent, own.part));
            assert!(read.translation.abs_diff_eq(own.translation, 1e-5));
            assert!(read.rotation.abs_diff_eq(own.rotation, 1e-5));
        }
        for (read, own) in read.model.meshes.iter().zip(&scene.model.meshes) {
            assert_eq!((read.part, read.culling), (own.part, own.culling));
            assert_eq!(read.indices.len(), own.indices.len());
            // The triangles face the same way.
            for (corner, own_corner) in read.indices.iter().zip(&own.indices) {
                let corner = &read.vertices[*corner as usize];
                let own = &own.vertices[*own_corner as usize];
                assert_eq!((corner.joints[0], corner.weights), (own.joints[0], own.weights));
                assert!(
                    corner.position.abs_diff_eq(own.position, 1e-5),
                    "{corner:?} {own:?}"
                );
                assert!(corner.normal.abs_diff_eq(own.normal, 1e-5), "{corner:?} {own:?}");
                assert!(corner.coordinates.abs_diff_eq(own.coordinates, 1e-6));
            }
        }
        let (material, own) = (&read.model.materials[0], &scene.model.materials[0]);
        let colour = if format.has_colours_under_images() {
            own.diffuse
        } else {
            Vec3::ONE
        };
        assert!(material.diffuse.abs_diff_eq(colour, 1e-4), "{material:?}");
        assert!((material.alpha - own.alpha).abs() < 1e-5, "{material:?}");
        let (layer, own) = (&material.layers[0], &own.layers[0]);
        assert_eq!(layer.wrap, own.wrap);
        assert!(layer.placement.abs_diff_eq(own.placement, 1e-5), "{layer:?}");
    }

    #[test]
    fn a_joint_that_is_left_out_is_not_in_the_file() {
        let mut scene = scene();
        scene.model.meshes[0].joint = 0;
        for vertex in &mut scene.model.meshes[0].vertices {
            vertex.joints = [0; 4];
        }
        let export = SceneExport {
            scene: &scene,
            names: &SceneNames::default(),
            movements: &[],
            left_out: &BTreeSet::from([1]),
        };
        for format in [SceneFormat::Glb, SceneFormat::Fbx, SceneFormat::Arc] {
            let file = export.write(format).expect("a file");
            let read = SceneFile::decode(&SourceFile::alone(&file)).expect("a valid file");
            assert_eq!(read.model.skeleton.joints.len(), 2);
            assert_eq!(read.model.meshes[1].vertices[0].joints[0], 1);
        }
    }

    #[test]
    fn a_piece_that_has_several_roots_stays_one() {
        let mut scene = scene();
        let joints = joints();
        let mut roots = joints[..2].to_vec();
        roots[1].parent = None;
        let mut all = roots.clone();
        all.push(joints[2].clone());
        Arc::make_mut(&mut scene.pieces[0].skeleton).joints = roots;
        Arc::make_mut(&mut scene.model.skeleton).joints = all;
        let export = SceneExport {
            scene: &scene,
            names: &SceneNames::default(),
            movements: &[],
            left_out: &BTreeSet::new(),
        };
        for format in [SceneFormat::Glb, SceneFormat::Fbx, SceneFormat::Arc] {
            let file = export.write(format).expect("a file");
            let read = SceneFile::decode(&SourceFile::alone(&file)).expect("a valid file");
            assert_eq!(read.pieces.len(), 2);
            assert_eq!(read.pieces[0].skeleton.joints.len(), 3);
        }
    }
}
