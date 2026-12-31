use std::ops::Range;

use glam::Affine3A;

use super::ExchangeNode;
use crate::skeleton::Joint;

/// The nodes of a file as joints, parents before children.
///
/// Each node at the top of the file starts a part of the model, the first one being the body.
/// A node that only holds something, and that nothing hangs from, is no joint.
#[derive(Debug, Default)]
pub(super) struct ExchangeJoints {
    pub(super) joints: Vec<Joint>,
    /// Transform of each node at rest, relative to the model.
    pub(super) rest: Vec<Affine3A>,
    /// Joint of each node.
    places: Vec<Option<usize>>,
    pub(super) part_count: usize,
}

impl ExchangeJoints {
    pub(super) fn new(nodes: &[ExchangeNode]) -> Self {
        let mut joints = Self::default();
        for (index, node) in nodes.iter().enumerate() {
            let rotation = Joint::angles(node.rotation.normalize());
            let local = Joint::transform(node.translation, rotation, node.scale);
            let parent = node.parent;
            let rest = parent.map_or(local, |parent| joints.rest[parent] * local);
            joints.rest.push(rest);
            // What hangs from a node comes just after it.
            let has_children = nodes
                .get(index + 1)
                .is_some_and(|next| next.parent == Some(index));
            if node.is_holder && !has_children {
                joints.places.push(None);
                continue;
            }
            if parent.is_none() {
                joints.part_count += 1;
            }
            joints.places.push(Some(joints.joints.len()));
            joints.joints.push(Joint {
                parent: parent.and_then(|parent| joints.places[parent]),
                part: joints.part_count - 1,
                translation: node.translation,
                rotation,
                scale: node.scale,
                inverse_bind: if rest.matrix3.determinant() == 0.0 {
                    Affine3A::IDENTITY
                } else {
                    rest.inverse()
                },
            });
        }
        joints
    }

    /// Joint of a node, if it is one.
    pub(super) fn place(&self, node: usize) -> Option<usize> {
        self.places.get(node).copied().flatten()
    }

    /// The joints of a part.
    pub(super) fn of_part(&self, part: usize) -> Range<usize> {
        let first = self.joints.partition_point(|joint| joint.part < part);
        let end = self.joints.partition_point(|joint| joint.part <= part);
        first..end
    }
}

#[cfg(test)]
mod tests {
    use glam::{Quat, Vec3};

    use super::*;

    fn node(parent: Option<usize>, is_holder: bool) -> ExchangeNode {
        ExchangeNode {
            name: None,
            parent,
            translation: Vec3::X,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            is_holder,
        }
    }

    #[test]
    fn what_only_holds_something_is_no_joint() {
        let nodes = [
            node(None, true),
            node(None, false),
            node(Some(1), true),
            node(Some(1), true),
            node(Some(3), false),
            node(None, false),
        ];
        let joints = ExchangeJoints::new(&nodes);
        let places: Vec<_> = (0..nodes.len()).map(|node| joints.place(node)).collect();
        assert_eq!(places, [None, Some(0), None, Some(1), Some(2), Some(3)]);
        let parents: Vec<_> = joints.joints.iter().map(|joint| joint.parent).collect();
        assert_eq!(parents, [None, Some(0), Some(1), None]);
        assert_eq!(joints.part_count, 2);
        assert_eq!((joints.of_part(0), joints.of_part(1)), (0..3, 3..4));
        assert_eq!(joints.rest[4].translation, (Vec3::X * 3.0).into());
    }
}
