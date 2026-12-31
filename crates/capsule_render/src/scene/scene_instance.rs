use capsule_model::material::Material;
use capsule_model::mesh::Vertex;
use capsule_model::scene::Fitting;
use capsule_model::skeleton::SkinnedJoint;
use glam::Vec3;

use crate::model::ModelResource;

/// A model, or a piece of one, placed in a scene.
#[derive(Debug, Clone)]
pub struct SceneInstance<'a> {
    /// The model.
    pub model: &'a ModelResource,
    /// Position in the model of the first of its joints.
    pub first_joint: usize,
    /// The joints in their pose.
    pub joints: Vec<SkinnedJoint>,
    /// Whether each of these joints shows its surfaces.
    pub visible_joints: Vec<bool>,
    /// Materials that replace those of the model, with their positions.
    pub materials: Vec<(usize, Material)>,
    /// Colour added to all of its colours, before the fog.
    pub glow: Vec3,
    /// Position of the only light that reaches it besides the one that comes from everywhere, or nothing when all do.
    pub only_light: Option<usize>,
    /// Whether the fog of the scene reaches it.
    pub is_in_fog: bool,
    /// Vertices that replace those of a mesh of the model, with the position of the mesh.
    pub vertices: Vec<(usize, Vec<Vertex>)>,
    /// Where it goes on a picture of another shape than the original one.
    pub fitting: Fitting,
}

impl SceneInstance<'_> {
    /// Position of a joint of the model among those of the instance.
    pub(crate) fn joint(&self, joint: usize) -> Option<usize> {
        joint
            .checked_sub(self.first_joint)
            .filter(|&joint| joint < self.joints.len())
    }
}
