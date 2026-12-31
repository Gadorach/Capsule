use capsule_model::mesh::{CORNERS_PER_TRIANGLE, Mesh, Vertex};
use capsule_model::scene::Fitting;
use capsule_screen::board::added::ShownActor;
use capsule_screen::board::{Actor, Layer, Shared};
use glam::{Affine3A, Vec3};

use super::Reading;
use super::actor_reader::actor_moments;
use super::piece_moment::PieceMoment;
use crate::screen::changes::{PieceName, ScreenPiece};

/// A piece that a layer shows and that the player can change.
#[derive(Debug, Clone)]
pub struct ReadActor {
    /// Which one it is.
    pub piece: ScreenPiece,
    actor: Shared<Actor>,
    /// What it shows, with one thing at least.
    moments: Vec<PieceMoment>,
}

/// Reads what the player can change among what a layer shows, `view` going from the layer to its camera.
pub fn read_actors(
    actors: &[ShownActor],
    reading: Reading,
    view: &Affine3A,
    layer: &Layer,
) -> Vec<ReadActor> {
    let read = actors.iter().filter_map(|shown| {
        let moments = actor_moments(shown, reading, view, layer);
        if moments.is_empty() {
            return None;
        }
        let piece = match &shown.name {
            Some(name) => ScreenPiece::Added(name.clone()),
            None => {
                let actor = shown.actor.lock();
                let (file, piece) = actor.source.piece_of_file(actor.piece)?;
                PieceName::new(file, piece).into()
            }
        };
        Some(ReadActor {
            piece,
            actor: shown.actor.clone(),
            moments,
        })
    });
    read.collect()
}

impl ReadActor {
    /// Whether it lets something be seen of it.
    pub fn is_opaque(&self) -> bool {
        self.actor.lock().opacity > 0.0
    }

    /// The first joint, in the layer.
    pub fn root(&self) -> Affine3A {
        let joints = self.moments.iter().flat_map(|moment| &moment.joints);
        joints.copied().next().unwrap_or(Affine3A::IDENTITY)
    }

    /// Where it goes on a picture of another shape than the original one.
    pub fn fitting(&self) -> Fitting {
        self.moments
            .first()
            .map_or_else(Fitting::default, |moment| moment.fitting)
    }

    /// The triangles of the joints that are shown, `place` telling where the places of the layer are, if they are
    /// anywhere.
    pub fn triangles<T: Copy>(&self, place: impl Fn(Vec3, Fitting) -> Option<T>) -> Vec<[T; 3]> {
        let actor = self.actor.lock();
        let moments = self.moments.iter();
        moments
            .flat_map(|moment| triangles(&actor, moment, &place))
            .collect()
    }
}

/// The triangles of one of the things an actor shows.
fn triangles<T: Copy>(
    actor: &Actor,
    moment: &PieceMoment,
    place: &impl Fn(Vec3, Fitting) -> Option<T>,
) -> Vec<[T; 3]> {
    let instance = moment.instance(&[], 1.0);
    let joints: Vec<Affine3A> = instance.joints.iter().map(|joint| joint.skin).collect();
    let place = |vertex: &Vertex| {
        let shares = vertex.joints.iter().zip(vertex.weights);
        let whole: Vec3 = shares
            .filter(|(_, weight)| *weight > 0.0)
            .filter_map(|(joint, weight)| {
                let joint = usize::from(*joint).checked_sub(moment.first_joint)?;
                Some(joints.get(joint)?.transform_point3(vertex.position) * weight)
            })
            .sum();
        place(whole, moment.fitting)
    };
    let is_shown = |mesh: &&Mesh| {
        let joint = mesh.joint.checked_sub(moment.first_joint);
        joint.is_some_and(|joint| moment.visible_joints.get(joint) == Some(&true))
    };
    let meshes = actor.scene.model.meshes.iter().filter(is_shown);
    let triangles = meshes.flat_map(|mesh| {
        let places: Vec<_> = mesh.vertices.iter().map(place).collect();
        let (triangles, _) = mesh.indices.as_chunks::<CORNERS_PER_TRIANGLE>();
        let triangles = triangles.iter().filter_map(move |corners| {
            let [first, second, third] = corners.map(|corner| places.get(corner as usize).copied().flatten());
            Some([first?, second?, third?])
        });
        triangles.collect::<Vec<_>>()
    });
    triangles.collect()
}
