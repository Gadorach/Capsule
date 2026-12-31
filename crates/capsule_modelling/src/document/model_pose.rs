use capsule_model::scene::{BodyMotion, PieceMoment, PiecePose};
use capsule_model::skeleton::Attachment;

use super::{ModelDocument, PoseMoment};

/// The joints of every part of a model at one moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelPose {
    /// The pose of each part.
    pub parts: Vec<PiecePose>,
}

impl ModelPose {
    /// Computes the pose of a model.
    #[must_use]
    pub fn new(document: &ModelDocument, moment: &PoseMoment) -> Self {
        let movement = moment.movement.and_then(|(movement, frame)| {
            let movement = document.movements.get(movement)?;
            Some((movement, frame))
        });
        let mut parts: Vec<PiecePose> = Vec::with_capacity(document.parts.len());
        for (position, part) in document.parts.iter().enumerate() {
            let own = movement.filter(|(movement, _)| movement.owner.part() == position);
            let mut pose = part.piece(0).pose(&PieceMoment {
                animation: own.map(|(movement, frame)| (&movement.animation, frame)),
                motion: own.map_or_else(BodyMotion::default, |(movement, _)| movement.motion),
                ..PieceMoment::default()
            });
            let held = moment.held.iter().find(|held| held.part == position);
            if let (Some(held), Some(body)) = (held, parts.first()) {
                hold(held, document, body, &mut pose);
            }
            parts.push(pose);
        }
        Self { parts }
    }
}

/// Puts a part where the body holds it.
fn hold(held: &Attachment, document: &ModelDocument, body: &PiecePose, pose: &mut PiecePose) {
    let holder = document.base.model.skeleton.joint_in(held.slot);
    let holder = holder.and_then(|joint| body.joints.get(joint));
    let Some((holder, root)) = holder.zip(pose.joints.first()) else {
        return;
    };
    let movement = held.placement(holder) * root.inverse();
    for joint in &mut pose.joints {
        *joint = movement * *joint;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use capsule_model::model::Model;
    use capsule_model::scene::SceneFile;
    use capsule_model::skeleton::{Joint, Skeleton};
    use glam::{Affine3A, Vec3};

    use super::*;
    use crate::document::{DocumentJoint, DocumentPart};

    fn joint(parent: Option<usize>, translation: Vec3) -> DocumentJoint {
        DocumentJoint {
            name: None,
            joint: Joint {
                parent,
                part: 0,
                translation,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                inverse_bind: Affine3A::IDENTITY,
            },
            is_hidden: false,
            faces_camera: false,
            is_removed: false,
        }
    }

    #[test]
    fn a_weapon_goes_where_the_hand_is() {
        let part = |joints| {
            Arc::new(DocumentPart {
                joints,
                ..DocumentPart::default()
            })
        };
        let model = Model {
            skeleton: Arc::new(Skeleton {
                joints: Vec::new(),
                slots: vec![0, 7],
            }),
            ..Model::default()
        };
        let document = ModelDocument {
            base: Arc::new(SceneFile {
                model,
                ..SceneFile::default()
            }),
            parts: vec![
                part(vec![joint(None, Vec3::X), joint(Some(0), Vec3::Y)]),
                part(vec![joint(None, Vec3::ONE * 5.0), joint(Some(0), Vec3::Z)]),
            ],
            ..ModelDocument::default()
        };
        let held = [Attachment::in_degrees(1, 7, Vec3::Y, Vec3::ZERO)];
        let pose = ModelPose::new(
            &document,
            &PoseMoment {
                held: &held,
                ..PoseMoment::default()
            },
        );
        let places = |part: usize| {
            let joints = pose.parts[part].joints.iter();
            joints
                .map(|joint| Vec3::from(joint.translation))
                .collect::<Vec<_>>()
        };
        assert_eq!(places(0), [Vec3::X, Vec3::new(1.0, 1.0, 0.0)]);
        assert_eq!(places(1), [Vec3::new(1.0, 2.0, 0.0), Vec3::new(1.0, 2.0, 1.0)]);
    }
}
