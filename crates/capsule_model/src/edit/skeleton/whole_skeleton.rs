use std::sync::Arc;

use crate::scene::{SceneFile, ScenePiece};
use crate::skeleton::{Joint, Skeleton};

/// Slot of the first joint that is added to a body, no file having as many.
pub const FIRST_ADDED_SLOT: usize = 1 << 8;

/// Gives a model the joints of some pieces, the joints of the whole model and those of the surfaces following them.
///
/// `pieces` has every piece of the model, those that have not changed too.
pub(in crate::edit) fn lay_joints(scene: &mut SceneFile, mut pieces: Vec<ScenePiece>) {
    let mut first_joint = 0;
    let moves: Vec<_> = pieces
        .iter_mut()
        .map(|piece| {
            let old = std::mem::replace(&mut piece.first_joint, first_joint);
            first_joint += piece.skeleton.joints.len();
            (old, piece.first_joint)
        })
        .collect();
    for mesh in &mut scene.model.meshes {
        let Some((old, new)) = moves.get(mesh.part).filter(|(old, new)| old != new) else {
            continue;
        };
        let moved = |joint: usize| (joint + new).saturating_sub(*old);
        mesh.joint = moved(mesh.joint);
        for joint in mesh.vertices.iter_mut().flat_map(|vertex| &mut vertex.joints) {
            *joint = u16::try_from(moved((*joint).into())).unwrap_or(u16::MAX);
        }
    }
    let joints = pieces.iter().enumerate().flat_map(|(part, piece)| {
        piece.skeleton.joints.iter().map(move |joint| Joint {
            parent: joint.parent.map(|parent| piece.first_joint + parent),
            part,
            ..joint.clone()
        })
    });
    let body_joint_count = pieces.first().map_or(0, |body| body.skeleton.joints.len());
    let mut slots = scene.model.skeleton.slots.clone();
    let added = body_joint_count.saturating_sub(slots.len());
    slots.extend((FIRST_ADDED_SLOT..).take(added));
    scene.model.skeleton = Arc::new(Skeleton {
        joints: joints.collect(),
        slots,
    });
    scene.pieces = pieces;
}
