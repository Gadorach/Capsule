use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_model::edit::{AddedJoint, Fingerprint, JointEdit, PartEdit};
use capsule_model::scene::ScenePiece;
use glam::Vec3;

use crate::document::model_document::part as file_part;
use crate::document::{DocumentJoint, DocumentPart, ModelDocument};

impl ModelDocument {
    /// Gives some parts the joints they had, `pieces` being those of the model once changed.
    pub(super) fn resume_joints(&mut self, edits: &BTreeMap<usize, PartEdit>, pieces: &[ScenePiece]) {
        for (part, edit) in edits {
            let Some((own, piece)) = self.parts.get_mut(*part).zip(pieces.get(*part)) else {
                continue;
            };
            let mut joints = file_part(piece).joints;
            for (joint, change) in &edit.joints {
                if let Some(joint) = joints.get_mut(*joint) {
                    joint.name.clone_from(&change.name);
                    joint.is_removed = change.is_removed;
                }
            }
            let first_added = joints.len().saturating_sub(edit.added.len());
            for (joint, added) in joints.iter_mut().skip(first_added).zip(&edit.added) {
                joint.name.clone_from(&added.name);
                joint.is_removed = added.is_removed;
            }
            Arc::make_mut(own).joints = joints;
        }
    }

    /// What has been changed in the joints since the file, by their part.
    pub(super) fn joint_changes(&self) -> BTreeMap<usize, PartEdit> {
        let parts = self.parts.iter().zip(&self.base.pieces).enumerate();
        let changes = parts.map(|(part, (now, piece))| (part, changed_joints(&file_part(piece), now, piece)));
        changes.filter(|(_, edit)| !edit.is_none()).collect()
    }
}

/// What goes from the joints of a part of the file to what they are now.
fn changed_joints(file: &DocumentPart, now: &DocumentPart, piece: &ScenePiece) -> PartEdit {
    let joints = file.joints.iter().zip(&now.joints).enumerate();
    let joints = joints.map(|(position, (old, new))| (position, changed_joint(old, new)));
    let added = now.joints.iter().skip(file.joints.len()).map(|added| AddedJoint {
        name: added.name.clone(),
        parent: added.joint.parent.unwrap_or_default(),
        translation: added.joint.translation,
        rotation: added.joint.rotation,
        scale: added.joint.scale,
        is_hidden: added.is_hidden,
        faces_camera: added.faces_camera,
        is_removed: added.is_removed,
    });
    PartEdit {
        made_on: Some(Fingerprint::of_joints(&piece.skeleton.joints)),
        joints: joints.filter(|(_, edit)| !edit.is_none()).collect(),
        added: added.collect(),
    }
}

fn changed_joint(old: &DocumentJoint, new: &DocumentJoint) -> JointEdit {
    let step = |old: Vec3, new: Vec3| if old == new { Vec3::ZERO } else { new - old };
    JointEdit {
        name: new.name.clone(),
        parent: new.joint.parent.filter(|_| new.joint.parent != old.joint.parent),
        moved: step(old.joint.translation, new.joint.translation),
        turned: step(old.joint.rotation, new.joint.rotation),
        resized: step(old.joint.scale, new.joint.scale),
        is_hidden: (new.is_hidden != old.is_hidden).then_some(new.is_hidden),
        faces_camera: (new.faces_camera != old.faces_camera).then_some(new.faces_camera),
        is_removed: new.is_removed,
    }
}
