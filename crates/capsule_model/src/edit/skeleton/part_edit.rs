use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Affine3A;
use serde::{Deserialize, Serialize};

use super::{AddedJoint, JointEdit};
use crate::edit::fields::positions;
use crate::edit::{Fingerprint, ModelEditError};
use crate::scene::ScenePiece;
use crate::skeleton::{Joint, Skeleton};

/// What has been changed in the joints of a part.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PartEdit {
    /// The joints of the file as they were when it was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_on: Option<Fingerprint>,
    /// The joints of the file that have changed, by their positions in the part.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", with = "positions")]
    pub joints: BTreeMap<usize, JointEdit>,
    /// The joints that are added after them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<AddedJoint>,
}

impl PartEdit {
    /// Whether it changes nothing.
    #[must_use]
    pub fn is_none(&self) -> bool {
        self.joints.is_empty() && self.added.is_empty()
    }

    /// A piece with its joints changed, `part` being its position in the model.
    ///
    /// What a joint carries is moved with the surfaces, so that the model at rest stays the one its vertices make.
    ///
    /// # Errors
    /// Fails when it was made on other joints, or when a joint does not come after the one it follows.
    pub fn apply(&self, part: usize, piece: &ScenePiece) -> Result<ScenePiece, ModelEditError> {
        let mut joints = piece.skeleton.joints.clone();
        if self.made_on != Some(Fingerprint::of_joints(&joints)) {
            return Err(ModelEditError::OtherJoints { part });
        }
        let mut changed = piece.clone();
        let old = rest_places(&joints);
        let binds = old.iter().zip(&joints);
        let mut binds: Vec<_> = binds.map(|(place, joint)| *place * joint.inverse_bind).collect();
        let missing = |joint| ModelEditError::MissingJoint { part, joint };
        for (position, change) in &self.joints {
            change.place(joints.get_mut(*position).ok_or(missing(*position))?);
            flag(&mut changed.hidden_joints, *position, change.is_hidden);
            flag(&mut changed.facing_joints, *position, change.faces_camera);
        }
        for added in &self.added {
            let position = joints.len();
            let parent = joints.get(added.parent).ok_or(missing(added.parent))?;
            joints.push(Joint {
                parent: Some(added.parent),
                translation: added.translation,
                rotation: added.rotation,
                scale: added.scale,
                ..parent.clone()
            });
            binds.push(binds[added.parent]);
            flag(&mut changed.hidden_joints, position, Some(added.is_hidden));
            flag(&mut changed.facing_joints, position, Some(added.faces_camera));
        }
        let mut joints_before_parents = joints.iter().enumerate().filter(|(position, joint)| {
            let parent = joint.parent;
            parent.is_some_and(|parent| parent >= *position)
        });
        if let Some((joint, _)) = joints_before_parents.next() {
            return Err(ModelEditError::WrongParent { part, joint });
        }
        for (position, place) in rest_places(&joints).into_iter().enumerate() {
            let bind = place.inverse() * binds[position];
            if old.get(position) != Some(&place) && bind.is_finite() {
                joints[position].inverse_bind = bind;
            }
        }
        changed.skeleton = Arc::new(Skeleton {
            slots: (0..joints.len()).collect(),
            joints,
        });
        Ok(changed)
    }
}

/// Puts a joint among some others, or takes it away, unless nothing is said of it.
fn flag(flagged: &mut Vec<usize>, joint: usize, is_on: Option<bool>) {
    let place = flagged.binary_search(&joint);
    match (is_on, place) {
        (Some(true), Err(place)) => flagged.insert(place, joint),
        (Some(false), Ok(place)) => _ = flagged.remove(place),
        (Some(true), Ok(_)) | (Some(false), Err(_)) | (None, _) => {}
    }
}

/// Where each joint is in its part at rest, a joint that does not come after its parent being placed without it.
fn rest_places(joints: &[Joint]) -> Vec<Affine3A> {
    let mut places: Vec<Affine3A> = Vec::with_capacity(joints.len());
    for joint in joints {
        let place = Joint::transform(joint.translation, joint.rotation, joint.scale);
        let parent = joint.parent.and_then(|parent| places.get(parent));
        places.push(parent.map_or(place, |parent| *parent * place));
    }
    places
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    /// Two joints, the second one being 1 above the first one and facing the camera.
    fn piece() -> ScenePiece {
        let first = Joint {
            parent: None,
            part: 0,
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            inverse_bind: Affine3A::IDENTITY,
        };
        let second = Joint {
            parent: Some(0),
            translation: Vec3::Y,
            inverse_bind: Affine3A::from_translation(Vec3::NEG_Y),
            ..first.clone()
        };
        ScenePiece {
            skeleton: Arc::new(Skeleton {
                joints: vec![first, second],
                slots: vec![0, 1],
            }),
            facing_joints: vec![1],
            ..ScenePiece::default()
        }
    }

    fn edit(joint: usize, change: JointEdit) -> PartEdit {
        PartEdit {
            made_on: Some(Fingerprint::of_joints(&piece().skeleton.joints)),
            joints: [(joint, change)].into(),
            added: Vec::new(),
        }
    }

    #[test]
    fn a_joint_that_moves_still_starts_at_its_vertices() {
        let mut edit = edit(
            1,
            JointEdit {
                moved: Vec3::X,
                is_hidden: Some(true),
                faces_camera: Some(false),
                ..JointEdit::default()
            },
        );
        edit.added.push(AddedJoint {
            parent: 1,
            translation: Vec3::Z,
            ..AddedJoint::default()
        });
        let changed = edit.apply(0, &piece()).expect("two joints");
        assert_eq!((changed.hidden_joints, changed.facing_joints), (vec![1], vec![]));
        let joints = &changed.skeleton.joints;
        for (joint, place) in joints.iter().zip(rest_places(joints)) {
            assert!((place * joint.inverse_bind).abs_diff_eq(Affine3A::IDENTITY, 1e-6));
        }
        assert_eq!((joints.len(), joints[2].parent), (3, Some(1)));
        assert_eq!(changed.skeleton.slots, [0, 1, 2]);
    }

    #[test]
    fn a_joint_comes_after_the_one_it_follows() {
        let follow = |joint, parent| {
            let change = JointEdit {
                parent: Some(parent),
                ..JointEdit::default()
            };
            edit(joint, change).apply(3, &piece()).map(|_| ())
        };
        assert_eq!(
            follow(1, 1),
            Err(ModelEditError::WrongParent { part: 3, joint: 1 })
        );
        assert_eq!(
            follow(5, 0),
            Err(ModelEditError::MissingJoint { part: 3, joint: 5 })
        );
    }

    #[test]
    fn other_joints_are_refused() {
        let mut other = piece();
        Arc::make_mut(&mut other.skeleton).joints[1].translation = Vec3::Z;
        let refused = edit(1, JointEdit::default()).apply(0, &other);
        assert_eq!(refused, Err(ModelEditError::OtherJoints { part: 0 }));
    }
}
