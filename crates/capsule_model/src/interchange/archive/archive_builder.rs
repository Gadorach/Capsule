use std::collections::{BTreeSet, HashMap};

use glam::Affine3A;

use super::joint_flags::{CARRIES_SHARED_SURFACES, SHARES_VERTICES, material_flags, tell_branches};
use super::joint_tree::JointTree;
use super::shown_objects::ShownObjects;
use crate::hsd::{ArchiveWriter, PublicSymbol};
use crate::interchange::scene_export::name_of;
use crate::interchange::{ExportError, SceneExport};
use crate::material::{WrittenLayer, encode_material};
use crate::mesh::{WrittenMesh, encode_object, link_objects};
use crate::model::SCENE_SYMBOL;
use crate::scene::{LayerAnimation, PieceAnimation, WrittenPiece};
use crate::skeleton::{Joint, encode_inverse_bind, set_joint_flags};
use crate::texture::encode;

const SCENE_SIZE: usize = 0x10;

/// Writes a scene as the files of the game have it.
///
/// Its camera, its lights and its fog are left out.
#[derive(Debug, Default)]
pub(in crate::interchange) struct ArchiveBuilder {
    writer: ArchiveWriter,
    /// What has a name, with its place.
    names: Vec<PublicSymbol>,
    /// Where the images of the model are.
    images: Vec<usize>,
    /// Where its materials that are already written are, by their positions.
    materials: HashMap<usize, usize>,
}

impl ArchiveBuilder {
    /// Writes the whole scene.
    pub(in crate::interchange) fn write(mut self, export: &SceneExport<'_>) -> Result<Vec<u8>, ExportError> {
        self.add_images(export)?;
        let rests = rests(&export.scene.model.skeleton.joints);
        let pieces = 0..export.scene.pieces.len();
        let pieces: Vec<_> = pieces
            .map(|piece| self.add_piece(export, piece, &rests))
            .collect();
        let scene = self.writer.structure(SCENE_SIZE);
        let list = self.writer.list(&pieces);
        self.writer.point(scene, list);
        let scene = PublicSymbol {
            name: SCENE_SYMBOL.to_owned(),
            offset: scene,
        };
        // The scene is found by its name, which something else can have too.
        let symbols: Vec<_> = [scene].into_iter().chain(self.names).collect();
        self.writer.finish(&symbols).ok_or(ExportError::Size)
    }

    fn add_images(&mut self, export: &SceneExport<'_>) -> Result<(), ExportError> {
        for (position, image) in export.scene.model.textures.iter().enumerate() {
            let place = encode(&mut self.writer, image).ok_or(ExportError::Size)?;
            self.name(name_of(&export.names.textures, position), place);
            self.images.push(place);
        }
        Ok(())
    }

    /// Writes a piece, and tells where it is.
    fn add_piece(&mut self, export: &SceneExport<'_>, piece: usize, rests: &[Affine3A]) -> usize {
        let mut tree = JointTree::write(&mut self.writer, export, piece);
        for (joint, place) in tree.places() {
            self.name(name_of(&export.names.joints, joint), place);
        }
        self.add_surfaces(export, piece, rests, &mut tree);
        tell_branches(&tree.joints, &mut tree.flags);
        for (joint, flags) in tree.joints.iter().zip(&tree.flags) {
            set_joint_flags(&mut self.writer, joint.place, *flags);
        }
        let movements = export.movements.iter().filter(|movement| movement.piece == piece);
        let movements: Vec<_> = movements.collect();
        let animations: Vec<&PieceAnimation> = movements.iter().map(|movement| movement.animation).collect();
        let written = WrittenPiece {
            joints: &tree.joints,
            images: &self.images,
        };
        let (set, places) = written.encode(&mut self.writer, &animations);
        for (movement, place) in movements.into_iter().zip(places) {
            self.name(Some(movement.name.clone()), place);
        }
        self.name(name_of(&export.names.pieces, piece), set);
        set
    }

    /// Writes the surfaces of a piece, and what they tell of the joints that carry them and move them.
    fn add_surfaces(
        &mut self,
        export: &SceneExport<'_>,
        piece: usize,
        rests: &[Affine3A],
        tree: &mut JointTree,
    ) {
        let model = &export.scene.model;
        let places = tree.places();
        let mut shared = BTreeSet::new();
        let mut shown = vec![ShownObjects::default(); tree.joints.len()];
        let surfaces = model.meshes.iter().enumerate();
        for (surface, mesh) in surfaces.filter(|(_, mesh)| mesh.part == piece && !mesh.indices.is_empty()) {
            let carrier = tree.positions.get(&mesh.joint).copied().unwrap_or_default();
            let written = WrittenMesh {
                mesh,
                joints: &model.skeleton.joints,
                rests,
                places: &places,
            };
            let moving = written.moving_joints();
            if !moving.is_empty() {
                tree.flags[carrier] |= CARRIES_SHARED_SURFACES;
                shared.extend(moving);
            }
            let polygons = written.encode(&mut self.writer);
            if let Some(first) = polygons.first() {
                self.name(name_of(&export.names.surfaces, surface), *first);
            }
            shown[carrier].add(&mut tree.joints[carrier], surface, mesh.material, &polygons);
        }
        for (carrier, (joint, shown)) in tree.joints.iter().zip(shown).enumerate() {
            let objects = joint
                .objects
                .iter()
                .zip(shown.polygons)
                .map(|(object, polygons)| {
                    let material = model.materials.get(object.material);
                    tree.flags[carrier] |= material.map_or(0, material_flags);
                    let material = self.material(export, object.material);
                    encode_object(&mut self.writer, material, &polygons)
                });
            let objects: Vec<_> = objects.collect();
            link_objects(&mut self.writer, joint.place, &objects);
        }
        for joint in shared {
            if let Some(position) = tree.positions.get(&joint) {
                tree.flags[*position] |= SHARES_VERTICES;
                encode_inverse_bind(&mut self.writer, places[&joint], &rests[joint].inverse());
            }
        }
    }

    /// Where a material is, which is written the first time it is needed.
    fn material(&mut self, export: &SceneExport<'_>, position: usize) -> Option<usize> {
        if let Some(place) = self.materials.get(&position) {
            return Some(*place);
        }
        let material = export.scene.model.materials.get(position)?;
        let layers = material.layers.iter().enumerate();
        let layers = layers.filter_map(|(number, layer)| {
            let movements = export.movements.iter().map(|movement| movement.animation);
            Some(WrittenLayer {
                layer,
                placement: LayerAnimation::placement_at_rest(movements, position, number, layer),
                image: self.images.get(layer.texture).copied()?,
            })
        });
        let layers: Vec<_> = layers.collect();
        let place = encode_material(&mut self.writer, material, &layers);
        self.name(name_of(&export.names.materials, position), place);
        self.materials.insert(position, place);
        Some(place)
    }

    fn name(&mut self, name: Option<String>, offset: usize) {
        self.names.extend(name.map(|name| PublicSymbol { name, offset }));
    }
}

/// Where the joints are at rest, relative to the model.
fn rests(joints: &[Joint]) -> Vec<Affine3A> {
    let mut rests: Vec<Affine3A> = Vec::with_capacity(joints.len());
    for joint in joints {
        let own = Joint::transform(joint.translation, joint.rotation, joint.scale);
        let above = joint.parent.and_then(|parent| rests.get(parent));
        rests.push(above.map_or(own, |above| *above * own));
    }
    rests
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use glam::{Vec2, Vec3, Vec4};

    use super::*;
    use crate::animation::{Interpolation, JointTracks, Keyframe, Track, VectorTrack};
    use crate::interchange::{NamedScene, SceneFormat, SceneNames};
    use crate::material::{BlendMode, DrawTurn, Material, TextureLayer, TexturePlacement};
    use crate::mesh::{CORNERS_PER_TRIANGLE, FaceCulling, Mesh, MeshShapes, Vertex};
    use crate::model::Model;
    use crate::scene::{MaterialAnimation, SceneFile, ScenePiece, VisibilityTracks};
    use crate::skeleton::Skeleton;
    use crate::source::{Decode, SourceFile};
    use crate::texture::TextureImage;

    /// Joints that follow one another in the first piece.
    const CHAIN: usize = 14;

    fn joints() -> Vec<Joint> {
        let mut joints: Vec<Joint> = Vec::new();
        let mut rest = Affine3A::IDENTITY;
        for joint in 0..=CHAIN {
            let is_alone = joint == 0 || joint == CHAIN;
            let (translation, rotation) = (Vec3::new(0.5, 1.0, 0.0), Vec3::new(0.0, 0.1, 0.2));
            let own = Joint::transform(translation, rotation, Vec3::ONE);
            rest = if is_alone { own } else { rest * own };
            joints.push(Joint {
                parent: (!is_alone).then(|| joint - 1),
                part: joint / CHAIN,
                translation,
                rotation,
                scale: Vec3::ONE,
                inverse_bind: rest.inverse(),
            });
        }
        joints
    }

    fn corner(place: usize, joints: [u16; 4], weights: [f32; 4]) -> Vertex {
        let place = place as f32;
        Vertex {
            position: Vec3::new(place, place % 2.0, 0.5),
            normal: Vec3::Z,
            coordinates: Vec2::new(place, 0.25),
            colour: Vec4::ONE,
            joints,
            weights,
        }
    }

    /// Triangles that follow one another, each corner of which has its own joints.
    fn strip(joint: usize, material: usize, vertices: Vec<Vertex>) -> Mesh {
        let last = u32::try_from(vertices.len()).expect("a few corners") - 2;
        Mesh {
            part: joint / CHAIN,
            joint,
            material,
            culling: FaceCulling::Back,
            indices: (0..last)
                .flat_map(|first| [first, first + 1, first + 2])
                .collect(),
            vertices,
            shapes: MeshShapes::default(),
        }
    }

    fn meshes() -> Vec<Mesh> {
        let shared = (0..CHAIN).map(|place| {
            let next = (place + 1) % CHAIN;
            corner(place, [place as u16, next as u16, 0, 0], [0.75, 0.25, 0.0, 0.0])
        });
        let whole = |joint: usize| {
            (0..4).map(move |place| corner(place, [joint as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]))
        };
        let mut face = strip(2, 1, whole(2).collect());
        let places = |shift: Vec3| whole(2).map(|corner| corner.position + shift).collect::<Vec<_>>();
        face.shapes.forms = vec![places(Vec3::ZERO), places(Vec3::Y)];
        vec![
            strip(0, 0, shared.collect()),
            face,
            strip(CHAIN, 0, whole(CHAIN).collect()),
        ]
    }

    fn track(first: f32, last: f32) -> Track {
        keys(first, last, Interpolation::Linear)
    }

    fn keys(first: f32, last: f32, interpolation: Interpolation) -> Track {
        let key = |frame, value| Keyframe {
            frame,
            value,
            arriving: 0.0,
            leaving: 0.0,
            interpolation,
        };
        Track {
            keys: vec![key(0.0, first), key(20.0, last)],
        }
    }

    fn movement() -> PieceAnimation {
        let mut turn = JointTracks::default();
        turn.rotation.axes[1] = track(0.0, 1.5);
        let still = VectorTrack::default();
        let mut red = still.clone();
        red.axes[0] = track(0.0, 1.0);
        let layer = LayerAnimation {
            layer: 0,
            rest: TexturePlacement::default(),
            // An image is never between two others.
            image: keys(0.0, 1.0, Interpolation::Hold),
            translation: [Track::default(), track(0.0, 2.0)],
            scale: Default::default(),
            rotation: Track::default(),
            amount: Track::default(),
            constant: still.clone().into(),
            registers: [still.clone().into(), still.into()],
        };
        PieceAnimation {
            length: 20.0,
            joints: BTreeMap::from([(3, turn)]),
            visibility: BTreeMap::from([(
                5,
                VisibilityTracks {
                    joint: Track::default(),
                    branch: track(1.0, 0.0),
                },
            )]),
            shapes: BTreeMap::from([(1, track(0.0, 1.0))]),
            materials: vec![MaterialAnimation {
                material: 1,
                diffuse: red.into(),
                layers: vec![layer],
                ..MaterialAnimation::default()
            }],
            paths: BTreeMap::new(),
        }
    }

    fn scene() -> NamedScene {
        let joints = joints();
        let mut body = ScenePiece::of_part(&joints, 0);
        body.hidden_joints = vec![3];
        body.facing_joints = vec![2];
        body.animations = vec![PieceAnimation::default(), movement()];
        let named = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        NamedScene {
            format: Some(SceneFormat::Arc),
            names: SceneNames {
                pieces: named(&["body", "sword"]),
                joints: (0..=CHAIN).map(|joint| format!("bone{joint}")).collect(),
                surfaces: named(&["skin", "face", "blade"]),
                materials: named(&["steel", "glass"]),
                textures: named(&["red", "blue"]),
            },
            movements: vec![vec![named(&["still"]), named(&["nod"])], Vec::new()],
            scene: SceneFile {
                pieces: vec![body, ScenePiece::of_part(&joints, 1)],
                camera: None,
                model: Model {
                    part_count: 2,
                    meshes: meshes(),
                    skeleton: Arc::new(Skeleton {
                        slots: (0..joints.len()).collect(),
                        joints,
                    }),
                    materials: vec![
                        Material::default(),
                        Material {
                            layers: vec![TextureLayer::showing(0)],
                            blend: BlendMode::Additive,
                            turn: DrawTurn::Middle,
                            ..Material::default()
                        },
                    ],
                    textures: [[255, 0, 0, 255], [0, 0, 255, 128]]
                        .map(|colour| TextureImage::new(1, 1, colour.into()))
                        .into(),
                    ..Model::default()
                },
            },
        }
    }

    #[test]
    fn a_scene_comes_back_with_its_movements_and_its_names() {
        let scene = scene();
        let file = scene.write(SceneFormat::Arc).expect("a small file");
        let read = NamedScene::read(&SourceFile::alone(&file)).expect("a valid file");
        assert_eq!((read.format, &read.names), (scene.format, &scene.names));
        assert_eq!(read.movements, scene.movements);
        for (read, own) in read.scene.pieces.iter().zip(&scene.scene.pieces) {
            assert_eq!(
                (&read.hidden_joints, &read.facing_joints),
                (&own.hidden_joints, &own.facing_joints)
            );
            assert_eq!(read.animations, own.animations);
        }
        let (read, own) = (&read.scene.model, &scene.scene.model);
        assert_eq!((&read.materials, &read.textures), (&own.materials, &own.textures));
        for (read, own) in read.meshes.iter().zip(&own.meshes) {
            assert_eq!(
                (read.joint, read.material, read.culling),
                (own.joint, own.material, own.culling)
            );
            assert_eq!(read.indices.len(), own.indices.len());
            for (read_corner, own_corner) in read.indices.iter().zip(&own.indices) {
                let (read_corner, own_corner) = (*read_corner as usize, *own_corner as usize);
                let (corner, before) = (read.vertices[read_corner], own.vertices[own_corner]);
                assert!(
                    corner.position.abs_diff_eq(before.position, 1e-4),
                    "{corner:?} {before:?}"
                );
                assert!(
                    corner.normal.abs_diff_eq(before.normal, 1e-4),
                    "{corner:?} {before:?}"
                );
                assert_eq!((corner.joints, corner.weights), (before.joints, before.weights));
                for (form, own_form) in read.shapes.forms.iter().zip(&own.shapes.forms) {
                    assert!(form[read_corner].abs_diff_eq(own_form[own_corner], 1e-4));
                }
            }
            assert_eq!(read.shapes.forms.len(), own.shapes.forms.len());
        }
    }

    #[test]
    fn a_surface_that_too_many_joints_move_is_several_polygons() {
        let scene = scene();
        let file = scene.write(SceneFormat::Arc).expect("a small file");
        let read = SceneFile::decode(&SourceFile::alone(&file)).expect("a valid file");
        let skin = read.model.meshes.iter().filter(|mesh| mesh.joint == 0);
        let counts: Vec<_> = skin
            .map(|mesh| mesh.indices.len() / CORNERS_PER_TRIANGLE)
            .collect();
        assert_eq!(counts, [8, 4]);
    }

    #[test]
    fn a_scene_without_a_name_has_none_when_it_is_read() {
        let scene = NamedScene {
            names: SceneNames::default(),
            ..scene()
        };
        let export = SceneExport {
            scene: &scene.scene,
            names: &scene.names,
            movements: &[],
            left_out: &BTreeSet::new(),
        };
        let file = export.write(SceneFormat::Arc).expect("a small file");
        let read = NamedScene::read(&SourceFile::alone(&file)).expect("a valid file");
        assert_eq!((read.format, read.names), (None, SceneNames::default()));
    }
}
