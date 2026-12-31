use std::sync::Arc;

use super::{SceneFile, ScenePiece};
use crate::model::Model;

/// Part of a model that carries the others.
const BODY: usize = 0;

impl SceneFile {
    /// A scene whose only piece is a whole model at rest, all its parts being hidden but its body.
    #[must_use]
    pub fn of_model(model: Model) -> Self {
        let joints = model.skeleton.joints.iter().enumerate();
        let hidden = joints.filter(|(_, joint)| joint.part != BODY);
        let piece = ScenePiece {
            skeleton: Arc::clone(&model.skeleton),
            hidden_joints: hidden.map(|(position, _)| position).collect(),
            ..ScenePiece::default()
        };
        Self {
            model,
            pieces: vec![piece],
            camera: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::scene::PieceMoment;
    use crate::skeleton::{Joint, Skeleton};

    #[test]
    fn only_the_body_of_a_model_is_seen() {
        let joint = |part, parent| Joint {
            parent,
            part,
            translation: Vec3::X,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let scene = SceneFile::of_model(Model {
            skeleton: Arc::new(Skeleton {
                joints: vec![joint(0, None), joint(0, Some(0)), joint(1, None)],
                slots: vec![0, 1],
            }),
            ..Model::default()
        });
        let pose = scene.pieces[0].pose(&PieceMoment::default());
        assert_eq!(pose.visible, [true, true, false]);
        assert_eq!(pose.joints[1].translation, Vec3::new(2.0, 0.0, 0.0).into());
    }
}
