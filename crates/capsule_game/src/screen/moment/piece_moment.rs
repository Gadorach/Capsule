use std::sync::Arc;

use capsule_model::material::Material;
use capsule_model::mesh::Vertex;
use capsule_model::motion::{Stride, transform_between};
use capsule_model::scene::{CameraMoment, Fitting};
use capsule_model::skeleton::{Skeleton, SkinnedJoint};
use capsule_render::model::ModelResource;
use capsule_render::scene::SceneInstance;
use glam::{Affine3A, Vec3};

use super::layer_view::free_step;

/// Which actor or which letter of a text something is: the address of its holder, and its position there.
pub(super) type PieceKey = (usize, usize);

/// Something a layer shows after a tick.
#[derive(Debug, Clone)]
pub struct PieceMoment {
    pub(super) key: PieceKey,
    pub(super) model: Arc<ModelResource>,
    /// Position in the model of the first joint.
    pub(super) first_joint: usize,
    /// What the joints move, or nothing when the vertices are placed as if each joint were at the origin.
    pub(super) skeleton: Option<Arc<Skeleton>>,
    /// Position in this skeleton of the first joint.
    pub(super) first_in_skeleton: usize,
    /// Place of each joint in the layer.
    pub(super) joints: Vec<Affine3A>,
    pub(super) visible_joints: Vec<bool>,
    /// Materials that replace those of the model, with their positions.
    pub(super) materials: Vec<(usize, Material)>,
    /// Vertices that replace those of a mesh of the model, with the position of the mesh.
    pub(super) vertices: Vec<(usize, Vec<Vertex>)>,
    /// Where it goes on a picture of another shape than the original one.
    pub(super) fitting: Fitting,
    /// Position of the only light that reaches it besides the one that comes from everywhere, or nothing when all do.
    pub(super) only_light: Option<usize>,
    pub(super) trace: Trace,
}

/// How a piece has come where it is.
#[derive(Debug, Clone, Default)]
pub(super) struct Trace {
    /// Position of the same piece in the layer before the last tick, or nothing when it has just appeared.
    origin: Option<usize>,
    /// Movement of each joint.
    strides: Vec<Stride>,
}

impl PieceMoment {
    /// Whether two moments can be those of the same thing.
    pub(super) fn is_like(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.model, &other.model)
            && self.first_joint == other.first_joint
            && self.joints.len() == other.joints.len()
    }

    /// Tells how the piece has come from what it was before the last tick, `origin` being its position there.
    pub(super) fn follow(&mut self, origin: usize, before: &Self, camera: Option<&CameraMoment>) {
        let joints = self.joints.iter().zip(&before.joints).enumerate();
        let strides = joints.map(|(index, (joint, previous))| {
            let is_new = self.visible_joints.get(index) != before.visible_joints.get(index);
            if is_new {
                return Stride::APPEARED;
            }
            let stride = before.trace.strides.get(index).copied().unwrap_or_default();
            let place = joint.translation.into();
            stride.next(place - previous.translation.to_vec3(), free_step(camera, place))
        });
        let strides: Vec<_> = strides.collect();
        let is_moved = strides.first().is_some_and(|root| root.is_jump());
        self.trace = Trace {
            origin: (!is_moved).then_some(origin),
            strides,
        };
    }

    /// The piece between the last two ticks, `before` being what the layer showed at the first one.
    pub(super) fn instance(&self, before: &[Self], share: f32) -> SceneInstance<'_> {
        let before = self.trace.origin.and_then(|origin| before.get(origin));
        let joints: Vec<Affine3A> = before.map_or_else(
            || self.joints.clone(),
            |before| {
                let joints = before.joints.iter().zip(&self.joints).zip(&self.trace.strides);
                let joints = joints.map(|((from, to), stride)| {
                    if stride.is_jump() {
                        *to
                    } else {
                        transform_between(from, to, share)
                    }
                });
                joints.collect()
            },
        );
        SceneInstance {
            model: &self.model,
            first_joint: self.first_joint,
            joints: match &self.skeleton {
                Some(skeleton) => skeleton.skin_from(self.first_in_skeleton, &joints).collect(),
                None => joints.into_iter().map(SkinnedJoint::from).collect(),
            },
            visible_joints: self.visible_joints.clone(),
            materials: self.materials_since(before, share),
            glow: Vec3::ZERO,
            only_light: self.only_light,
            is_in_fog: true,
            vertices: self.vertices_since(before, share),
            fitting: Fitting {
                hold: before.map_or(self.fitting.hold, |before| {
                    before.fitting.hold.lerp(self.fitting.hold, share)
                }),
                ..self.fitting
            },
        }
    }

    fn materials_since(&self, before: Option<&Self>, share: f32) -> Vec<(usize, Material)> {
        let materials = self.materials.iter().map(|(position, material)| {
            let before = before.and_then(|before| {
                let mut materials = before.materials.iter();
                materials.find(|(other, _)| other == position)
            });
            let material =
                before.map_or_else(|| material.clone(), |(_, before)| before.towards(material, share));
            (*position, material)
        });
        materials.collect()
    }

    fn vertices_since(&self, before: Option<&Self>, share: f32) -> Vec<(usize, Vec<Vertex>)> {
        let meshes = self.vertices.iter().map(|(position, vertices)| {
            let before = before.and_then(|before| {
                let mut meshes = before.vertices.iter();
                meshes.find(|(other, before)| other == position && before.len() == vertices.len())
            });
            let vertices = match before {
                None => vertices.clone(),
                Some((_, before)) => {
                    let vertices = before.iter().zip(vertices);
                    let between = vertices.map(|(from, to)| Vertex {
                        position: from.position.lerp(to.position, share),
                        ..*to
                    });
                    between.collect()
                }
            };
            (*position, vertices)
        });
        meshes.collect()
    }
}
