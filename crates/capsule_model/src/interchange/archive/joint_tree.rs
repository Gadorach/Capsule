use std::collections::HashMap;

use glam::{Affine3A, Vec3};

use super::joint_flags::rest_flags;
use crate::hsd::ArchiveWriter;
use crate::interchange::SceneExport;
use crate::scene::WrittenJoint;
use crate::skeleton::{Joint, encode_joint, link_joints};

/// The joints of a piece as the file has them: a single one carries all the others.
#[derive(Debug, Clone, Default)]
pub(super) struct JointTree {
    /// The joints, the first one carrying the others.
    pub(super) joints: Vec<WrittenJoint>,
    /// What each of them is and shows.
    pub(super) flags: Vec<u32>,
    /// Where those of the piece are in the list, by their positions in the model.
    pub(super) positions: HashMap<usize, usize>,
}

impl JointTree {
    /// Writes the joints of a piece, with one above them when no single one carries them all.
    pub(super) fn write(writer: &mut ArchiveWriter, export: &SceneExport<'_>, piece: usize) -> Self {
        let mut tree = Self::default();
        let joints = export.scene.model.skeleton.joints.iter().enumerate();
        let own = joints.filter(|(joint, own)| own.part == piece && !export.left_out.contains(joint));
        let own: Vec<_> = own.collect();
        if own.iter().filter(|(_, joint)| joint.parent.is_none()).count() != 1 {
            let above = Joint {
                parent: None,
                part: piece,
                translation: Vec3::ZERO,
                rotation: Vec3::ZERO,
                scale: Vec3::ONE,
                inverse_bind: Affine3A::IDENTITY,
            };
            tree.add(encode_joint(writer, &above), None, 0);
        }
        let scene = export.scene.pieces.get(piece);
        for (joint, own) in &own {
            // The parents come before their children, and the only one without a parent before all of them.
            tree.positions.insert(*joint, tree.joints.len());
            let position = scene.map(|scene| joint - scene.first_joint);
            let is_in = |list: Option<&Vec<usize>>| {
                list.zip(position)
                    .is_some_and(|(list, position)| list.contains(&position))
            };
            let is_hidden = is_in(scene.map(|scene| &scene.hidden_joints));
            let faces_camera = is_in(scene.map(|scene| &scene.facing_joints));
            let place = encode_joint(writer, own);
            tree.add(place, position, rest_flags(is_hidden, faces_camera));
        }
        for (joint, own) in &own {
            let child = tree.positions[joint];
            let parent = own.parent.and_then(|parent| tree.positions.get(&parent));
            let parent = parent.copied().unwrap_or_default();
            if child != parent {
                tree.joints[parent].children.push(child);
            }
        }
        for joint in &tree.joints {
            let children = joint.children.iter().map(|child| tree.joints[*child].place);
            link_joints(writer, joint.place, &children.collect::<Vec<_>>());
        }
        tree
    }

    /// Where the joints of the piece are in the file, by their positions in the model.
    pub(super) fn places(&self) -> HashMap<usize, usize> {
        let positions = self.positions.iter();
        positions
            .map(|(joint, position)| (*joint, self.joints[*position].place))
            .collect()
    }

    fn add(&mut self, place: usize, position: Option<usize>, flags: u32) {
        self.joints.push(WrittenJoint {
            place,
            position,
            ..WrittenJoint::default()
        });
        self.flags.push(flags);
    }
}
