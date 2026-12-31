//! Reads the same figure, exported by a modelling program in each format.
//!
//! It is a body of two bones that wears a skin, a hat with a feather, and a sun.

use std::fs;
use std::path::{Path, PathBuf};

use capsule_model::animation::{AnimationSet, JointTracks};
use capsule_model::collision::CollisionMesh;
use capsule_model::light::LightKind;
use capsule_model::material::Material;
use capsule_model::mesh::Vertex;
use capsule_model::model::Model;
use capsule_model::scene::{MovingModel, SceneFile};
use capsule_model::skeleton::Joint;
use capsule_model::source::{Decode, NeighbourError, Neighbours, SourceFile};
use capsule_model::texture::TextureImage;
use glam::Vec3;

const TOLERANCE: f32 = 1e-3;
/// Joints of the figure: the body, its two bones, the hat and its feather.
const JOINTS: usize = 5;

/// The folder the files are in.
#[derive(Debug)]
struct Folder(PathBuf);

impl Neighbours for Folder {
    fn read(&self, name: &str) -> Result<Vec<u8>, NeighbourError> {
        Ok(fs::read(self.0.join(name))?)
    }
}

fn folder() -> Folder {
    Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/files"))
}

fn content(name: &str) -> Vec<u8> {
    folder().read(name).expect("a file of the tests")
}

fn decode<T: Decode>(name: &str) -> T {
    let file = SourceFile {
        content: &content(name),
        neighbours: &folder(),
        edits: &[],
    };
    T::decode(&file).expect("a valid file")
}

/// A triangle with its look and what is on it.
struct Triangle<'a> {
    corners: [Vertex; 3],
    material: &'a Material,
    picture: Option<&'a TextureImage>,
}

fn triangles(model: &Model) -> Vec<Triangle<'_>> {
    let meshes = model.meshes.iter();
    let triangles = meshes.flat_map(|mesh| {
        let material = &model.materials[mesh.material];
        let layer = material.layers.first();
        let corners = mesh.indices.as_chunks().0.iter();
        corners.map(move |corners: &[u32; 3]| Triangle {
            corners: corners.map(|corner| mesh.vertices[corner as usize]),
            material,
            picture: layer.map(|layer| &model.textures[layer.texture]),
        })
    });
    triangles.collect()
}

fn is_near(first: f32, second: f32) -> bool {
    (first - second).abs() < TOLERANCE
}

fn is_same_corner(first: &Vertex, second: &Vertex) -> bool {
    let share = |vertex: &Vertex, joint: usize| -> f32 {
        let influences = vertex.joints.iter().zip(vertex.weights);
        let own = influences.filter(|(own, _)| usize::from(**own) == joint);
        own.map(|(_, weight)| weight).sum()
    };
    first.position.abs_diff_eq(second.position, TOLERANCE)
        && first.normal.abs_diff_eq(second.normal, TOLERANCE)
        && first.coordinates.abs_diff_eq(second.coordinates, TOLERANCE)
        && first.colour.abs_diff_eq(second.colour, TOLERANCE)
        && (0..JOINTS).all(|joint| is_near(share(first, joint), share(second, joint)))
}

fn is_same_triangle(first: &Triangle, second: &Triangle) -> bool {
    let is_turned = |turn: usize| {
        let mut corners = first.corners.iter().enumerate();
        corners.all(|(index, corner)| is_same_corner(corner, &second.corners[(index + turn) % 3]))
    };
    let (look, other) = (first.material, second.material);
    (0..3).any(is_turned)
        && look.diffuse.abs_diff_eq(other.diffuse, TOLERANCE)
        && is_near(look.alpha, other.alpha)
        && is_near(look.shininess, other.shininess)
        && look.blend == other.blend
        && look.colour_source == other.colour_source
        && look.layers.len() == other.layers.len()
        && first.picture == second.picture
}

#[test]
fn a_file_in_one_piece_and_one_in_text_are_the_same() {
    assert_eq!(decode::<Model>("figure.glb"), decode("figure.gltf"));
    assert_eq!(decode::<AnimationSet>("figure.glb"), decode("figure.gltf"));
}

#[test]
fn both_formats_have_the_same_joints() {
    let [first, second]: [Model; 2] = ["figure.glb", "figure.fbx"].map(decode);
    assert_eq!((first.skeleton.joints.len(), first.part_count), (JOINTS, 2));
    assert_eq!((second.skeleton.joints.len(), second.part_count), (JOINTS, 2));
    for (joint, other) in first.skeleton.joints.iter().zip(&second.skeleton.joints) {
        assert_eq!((joint.parent, joint.part), (other.parent, other.part));
        let place = |joint: &Joint| Joint::transform(joint.translation, joint.rotation, joint.scale);
        assert!(
            place(joint).abs_diff_eq(place(other), TOLERANCE),
            "{joint:?} {other:?}"
        );
        assert!(joint.inverse_bind.abs_diff_eq(other.inverse_bind, TOLERANCE));
    }
}

#[test]
fn both_formats_have_the_same_surfaces() {
    let [first, second]: [Model; 2] = ["figure.glb", "figure.fbx"].map(decode);
    let (first, second) = (triangles(&first), triangles(&second));
    assert_eq!(first.len(), second.len());
    for triangle in &first {
        let has_same = second.iter().any(|other| is_same_triangle(triangle, other));
        assert!(has_same, "{:?}", triangle.corners);
    }
    let has = |is_so: fn(&Triangle) -> bool| first.iter().any(is_so);
    assert!(has(|triangle| triangle.picture.is_some()));
    assert!(has(|triangle| triangle.material.has_specular));
    assert!(has(|triangle| triangle.corners[0].weights[1] > 0.0));
}

#[test]
fn both_formats_have_the_same_light() {
    let [first, second]: [Model; 2] = ["figure.glb", "figure.fbx"].map(decode);
    assert_eq!((first.lights.len(), second.lights.len()), (2, 2));
    for (light, other) in first.lights.iter().zip(&second.lights) {
        assert!(light.colour.abs_diff_eq(other.colour, TOLERANCE));
        let towards = |kind| match kind {
            LightKind::Directional { towards } => towards,
            _ => Vec3::ZERO,
        };
        let (towards, other) = (towards(light.kind), towards(other.kind));
        assert!(towards.abs_diff_eq(other, TOLERANCE), "{towards} {other}");
    }
    let sun = first.lights[0].colour;
    assert!(sun.abs_diff_eq(Vec3::new(1.0, 0.9, 0.5), TOLERANCE), "{sun}");
}

#[test]
fn both_formats_have_the_same_movement() {
    let [first, second]: [AnimationSet; 2] = ["figure.glb", "figure.fbx"].map(decode);
    let model: Model = decode("figure.glb");
    let clip = |set: &AnimationSet| set.clips[&set.names["wave"]].clone();
    let (first, second) = (clip(&first), clip(&second));
    // Thirty frames of a file that has as many in a second.
    assert!(is_near(first.length, 60.0) && is_near(second.length, 60.0));
    let still = JointTracks::default();
    let mut has_moved = false;
    for (index, joint) in model.skeleton.joints.iter().enumerate() {
        let place = |tracks: Option<&JointTracks>, frame: f32| {
            let tracks = tracks.unwrap_or(&still);
            Joint::transform(
                tracks.translation.sample(frame, joint.translation),
                tracks.rotation.sample(frame, joint.rotation),
                tracks.scale.sample(frame, joint.scale),
            )
        };
        for frame in 0..=60 {
            let frame = frame as f32;
            let [own, other] = [&first, &second].map(|clip| place(clip.tracks.get(&index), frame));
            assert!(
                own.abs_diff_eq(other, TOLERANCE),
                "{index} at {frame}: {own} {other}"
            );
            has_moved |= !own.abs_diff_eq(place(None, frame), 0.5);
        }
    }
    assert!(has_moved);
}

#[test]
fn what_is_at_the_top_of_a_file_is_a_piece_with_its_own_movements() {
    for name in ["figure.glb", "figure.fbx"] {
        let scene: SceneFile = decode(name);
        let [body, hat] = scene.pieces.as_slice() else {
            panic!("{name}: two pieces");
        };
        assert_eq!((body.first_joint, body.skeleton.joints.len()), (0, 3));
        assert_eq!((hat.first_joint, hat.skeleton.joints.len()), (3, 2));
        assert_eq!((body.animations.len(), hat.animations.len()), (1, 0));
        let moving: MovingModel = decode(name);
        assert_eq!(moving.movements.keys().collect::<Vec<_>>(), [&0]);
    }
}

#[test]
fn both_formats_have_the_same_collisions() {
    let [first, second]: [CollisionMesh; 2] = ["figure.glb", "figure.fbx"].map(decode);
    assert!(!first.triangles.is_empty());
    assert_eq!(first.triangles.len(), second.triangles.len());
    for triangle in &first.triangles {
        let middle = |corners: [Vec3; 3]| corners.iter().sum::<Vec3>() / 3.0;
        let has_same = second.triangles.iter().any(|other| {
            middle(triangle.corners).abs_diff_eq(middle(other.corners), TOLERANCE)
                && triangle.normal.abs_diff_eq(other.normal, TOLERANCE)
        });
        assert!(has_same, "{triangle:?}");
    }
}

#[test]
fn a_damaged_file_is_an_error_or_another_figure() {
    /// Places that are damaged in each file, one after the other.
    const PLACES: usize = 300;
    let folder = folder();
    for name in ["figure.glb", "figure.gltf", "figure.fbx"] {
        let whole = content(name);
        let mut errors = 0;
        for place in 0..PLACES {
            let position = place * whole.len() / PLACES;
            // Letters and numbers stay in a text, so that some files are still read.
            for damage in [b'0', b'9', u8::MAX] {
                let mut damaged = whole.clone();
                damaged[position] = damage;
                let file = SourceFile {
                    content: &damaged,
                    neighbours: &folder,
                    edits: &[],
                };
                errors += usize::from(Model::decode(&file).is_err());
                errors += usize::from(SceneFile::decode(&file).is_err());
                errors += usize::from(AnimationSet::decode(&file).is_err());
                errors += usize::from(CollisionMesh::decode(&file).is_err());
            }
            let cut = SourceFile {
                content: &whole[..position],
                neighbours: &folder,
                edits: &[],
            };
            assert!(Model::decode(&cut).is_err(), "{name} {position}");
        }
        assert!(errors > 0, "{name}");
    }
}
