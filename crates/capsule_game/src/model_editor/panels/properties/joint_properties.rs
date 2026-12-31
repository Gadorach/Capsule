use std::sync::Arc;

use capsule_modelling::outline::OutlineNode;
use capsule_modelling::session::EditOperation;
use capsule_modelling::skeleton::JointPlace;
use egui::Ui;

use super::property_rows::{PropertyRows, SHARE_SPEED};
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;
use crate::model_editor::work::WorkTools;

/// Change of a length for each point the mouse moves by, as a share of what the camera sees.
const LENGTH_SPEED: f32 = 0.002;

/// Draws what is known of a joint, and changes it.
pub(super) fn show_joint(
    ui: &mut Ui,
    texts: &InterfaceTexts,
    opened: &mut OpenedModel,
    tools: &WorkTools,
    [part, joint]: [usize; 2],
) {
    let document = opened.document();
    let joints = document.parts.get(part).map(|part| &part.joints);
    let Some((joints, shown)) = joints.and_then(|joints| Some((joints, joints.get(joint)?))) else {
        return;
    };
    let labels = NodeLabels { texts, document };
    let slots = &document.base.model.skeleton.slots;
    let slot = slots.get(joint).filter(|_| part == 0);
    let length = opened.camera.place().height * LENGTH_SPEED;
    let played = opened.session.state().played_place(part, joint);
    let before = played.unwrap_or_else(|| JointPlace::of(&shown.joint));
    let (mut place, mut changed, mut parent) = (before, shown.clone(), shown.joint.parent);
    PropertyRows::show(ui, texts, "joint properties", |rows| {
        rows.name(&mut changed.name);
        if let Some(slot) = slot {
            rows.text("slot", slot);
        }
        if let Some(parent) = &mut parent {
            let above = (0..joint).filter(|above| !joints[*above].is_removed);
            rows.position("parent", parent, above, |joint| {
                labels.node(OutlineNode::Joint { part, joint })
            });
        }
        rows.numbers("position", place.translation.as_mut(), length);
        rows.angles("rotation", place.rotation.as_mut());
        rows.numbers("size", place.scale.as_mut(), SHARE_SPEED);
        rows.flag("hidden", &mut changed.is_hidden);
        rows.flag("faces_camera", &mut changed.faces_camera);
    });
    let is_same = changed == *shown;
    let new_parent = parent.filter(|_| parent != shown.joint.parent);
    if place != before && played.is_some() {
        opened.hold_movement();
        let frame = opened.timeline.frame;
        opened.go_on("joint", EditOperation::PoseJoint { joint, frame, place });
    } else if place != before {
        let reach = tools.joint_reach;
        opened.go_on(
            "joint",
            EditOperation::PlaceJoint {
                part,
                joint,
                place,
                reach,
            },
        );
    } else if let Some(parent) = new_parent {
        opened.operate(EditOperation::SetParent { part, joint, parent });
    } else if !is_same {
        opened.session.change("joint name", |state| {
            Arc::make_mut(&mut state.document.parts[part]).joints[joint] = changed;
        });
    }
    ui.horizontal(|ui| {
        if ui.button(texts.interface("add_joint")).clicked() {
            opened.operate(EditOperation::AddJoint { part, parent: joint });
        }
        let is_first = parent.is_none();
        if ui
            .add_enabled(!is_first, egui::Button::new(texts.interface("delete")))
            .clicked()
        {
            opened.operate(EditOperation::RemoveJoints);
        }
    });
}
