use std::sync::Arc;

use capsule_model::scene::ScenePiece;
use capsule_model::skeleton::Skeleton;

use super::DocumentJoint;
use crate::mesh::EditMesh;

/// A part of a model, such as a body, a weapon or a piece of a scene.
#[derive(Debug, Clone, Default)]
pub struct DocumentPart {
    /// Its joints.
    pub joints: Vec<DocumentJoint>,
    /// The geometry of its surfaces, or nothing while it is the one of the file.
    pub geometry: Option<Arc<EditMesh>>,
}

impl DocumentPart {
    /// The part as a piece whose first joint is at a position in the model, without its movements.
    #[must_use]
    pub fn piece(&self, first_joint: usize) -> ScenePiece {
        let those = |is_one: fn(&DocumentJoint) -> bool| {
            let joints = self.joints.iter().enumerate();
            joints
                .filter(|(_, joint)| is_one(joint))
                .map(|(position, _)| position)
                .collect()
        };
        ScenePiece {
            first_joint,
            skeleton: Arc::new(Skeleton {
                joints: self.joints.iter().map(|joint| joint.joint.clone()).collect(),
                slots: (0..self.joints.len()).collect(),
            }),
            hidden_joints: those(|joint| joint.is_hidden),
            facing_joints: those(|joint| joint.faces_camera),
            animations: Vec::new(),
        }
    }
}
