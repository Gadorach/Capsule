use std::collections::BTreeMap;

use glam::Affine3A;

use super::{JointPlace, JointReach, JointTarget};
use crate::document::DocumentJoint;

/// The joints of a part once some of them have gone elsewhere.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct JointPlacing {
    /// The joints.
    pub(crate) joints: Vec<DocumentJoint>,
    /// What happens to the vertices that each joint carries, when they follow it.
    pub(crate) steps: BTreeMap<u16, Affine3A>,
}

impl JointPlacing {
    /// Puts some joints where they have to be, the others following those above them or staying where they were.
    ///
    /// What each joint carries stays where it was from it at rest, so that a model at rest is always the one its
    /// vertices make.
    pub(crate) fn new(
        before: &[DocumentJoint],
        targets: &BTreeMap<usize, JointTarget>,
        reach: JointReach,
    ) -> Self {
        let mut joints = before.to_vec();
        let old = rest_places(before);
        let mut new: Vec<Affine3A> = Vec::with_capacity(old.len());
        let mut steps = BTreeMap::new();
        // Goes from what the vertices are placed in to what the joints are placed in.
        let own = before
            .first()
            .map_or(Affine3A::IDENTITY, |root| old[0] * root.joint.inverse_bind);
        for (position, joint) in joints.iter_mut().enumerate() {
            let joint = &mut joint.joint;
            let place = JointPlace::of(joint);
            let parent = joint.parent.map_or(Affine3A::IDENTITY, |parent| new[parent]);
            let parent_stays = joint.parent.is_none_or(|parent| new[parent] == old[parent]);
            let place = match targets.get(&position) {
                Some(JointTarget::FromParent(place)) => *place,
                Some(JointTarget::InPart(target)) => place.moved_to(parent.inverse() * *target),
                None if parent_stays || reach == JointReach::Branch => place,
                None => place.moved_to(parent.inverse() * old[position]),
            };
            let is_same = place == JointPlace::of(joint) && parent_stays;
            place.give(joint);
            let there = if is_same {
                old[position]
            } else {
                parent * place.matrix()
            };
            new.push(there);
            if is_same {
                continue;
            }
            let bind = there.inverse() * old[position] * joint.inverse_bind;
            if bind.is_finite() {
                joint.inverse_bind = bind;
            }
            let step = own.inverse() * there * old[position].inverse() * own;
            if reach == JointReach::Branch && step.is_finite() {
                steps.extend(u16::try_from(position).ok().map(|joint| (joint, step)));
            }
        }
        Self { joints, steps }
    }
}

/// Where each joint is in its part at rest.
pub(crate) fn rest_places(joints: &[DocumentJoint]) -> Vec<Affine3A> {
    let mut places: Vec<Affine3A> = Vec::with_capacity(joints.len());
    for joint in joints {
        let place = JointPlace::of(&joint.joint).matrix();
        places.push(joint.joint.parent.map_or(place, |parent| places[parent] * place));
    }
    places
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::document::testing::two_parts;

    fn joints() -> Vec<DocumentJoint> {
        let mut joints = two_parts().parts[0].joints.clone();
        joints.push(joints[1].clone());
        joints[2].joint.parent = Some(1);
        joints[2].joint.inverse_bind = Affine3A::from_translation(Vec3::Y * -2.0);
        joints
    }

    fn placed(target: JointTarget, reach: JointReach) -> JointPlacing {
        JointPlacing::new(&joints(), &BTreeMap::from([(1, target)]), reach)
    }

    #[test]
    fn what_is_below_a_joint_follows_it() {
        let moved = Affine3A::from_translation(Vec3::new(0.0, 1.0, 5.0));
        let placing = placed(JointTarget::InPart(moved), JointReach::Branch);
        assert_eq!(placing.joints[1].joint.translation, Vec3::new(0.0, 1.0, 5.0));
        assert_eq!(placing.joints[2].joint.translation, Vec3::Y);
        let steps: Vec<_> = placing
            .steps
            .iter()
            .map(|(joint, step)| (*joint, step.translation))
            .collect();
        assert_eq!(steps, [(1, (Vec3::Z * 5.0).into()), (2, (Vec3::Z * 5.0).into())]);
        let bind = placing.joints[2]
            .joint
            .inverse_bind
            .transform_point3(Vec3::new(0.0, 2.0, 5.0));
        assert_eq!(bind, Vec3::ZERO);
    }

    #[test]
    fn a_joint_that_goes_alone_leaves_the_others_where_they_were() {
        let place = JointPlace {
            translation: Vec3::X,
            ..JointPlace::default()
        };
        let placing = placed(JointTarget::FromParent(place), JointReach::Alone);
        assert!(placing.steps.is_empty());
        assert_eq!(
            rest_places(&placing.joints)[2].translation,
            Vec3::new(0.0, 2.0, 0.0).into()
        );
        assert_eq!(
            placing.joints[1].joint.inverse_bind.translation,
            Vec3::NEG_X.into()
        );
        assert_eq!(
            placing.joints[2].joint.inverse_bind,
            joints()[2].joint.inverse_bind
        );
    }

    #[test]
    fn nothing_changes_when_every_joint_stays() {
        let place = JointPlace::of(&joints()[1].joint);
        let placing = placed(JointTarget::FromParent(place), JointReach::Branch);
        assert_eq!((placing.joints, placing.steps), (joints(), BTreeMap::new()));
    }
}
