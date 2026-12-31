use std::sync::Arc;

use capsule_model::mesh::{CORNERS_PER_TRIANGLE, FaceCulling};
use capsule_modelling::outline::OutlineNode;
use capsule_modelling::session::EditOperation;
use egui::Ui;

use super::look_titles::culling_title;
use super::property_rows::PropertyRows;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::NodeLabels;

/// Which side of a surface can be left out.
const CULLINGS: [FaceCulling; 3] = [FaceCulling::Back, FaceCulling::Front, FaceCulling::None];

/// Draws what is known of a surface, and changes it.
pub(super) fn show_surface(ui: &mut Ui, texts: &InterfaceTexts, opened: &mut OpenedModel, surface: usize) {
    let document = opened.document();
    let mesh = opened.assembly().meshes.get(surface);
    let Some((shown, mesh)) = document.surfaces.get(surface).zip(mesh) else {
        return;
    };
    let labels = NodeLabels { texts, document };
    let part = shown.part;
    let joints = document.parts.get(part).map_or(&[][..], |part| &part.joints);
    let mut changed = shown.as_ref().clone();
    let mut joint = shown.joint;
    let mut is_copied = false;
    PropertyRows::show(ui, texts, "surface properties", |rows| {
        rows.name(&mut changed.name);
        rows.text("vertices", mesh.vertices.len());
        rows.text("triangles", mesh.indices.len() / CORNERS_PER_TRIANGLE);
        let carriers = (0..joints.len()).filter(|joint| !joints[*joint].is_removed);
        rows.position("joint", &mut joint, carriers, |joint| {
            labels.node(OutlineNode::Joint { part, joint })
        });
        let materials = 0..document.materials.len();
        rows.position("material", &mut changed.material, materials, |material| {
            labels.node(OutlineNode::Material { surface, material })
        });
        rows.choice("culling", &mut changed.culling, &CULLINGS, culling_title);
    });
    let shares = document
        .surfaces
        .iter()
        .filter(|other| !other.is_removed && other.material == shown.material);
    if shares.count() > 1 && ui.button(texts.interface("own_material")).clicked() {
        is_copied = true;
    }
    let is_same = changed == **shown;
    let carrier = u16::try_from(joint).ok().filter(|_| joint != shown.joint);
    if let Some(joint) = carrier {
        opened.operate(EditOperation::Attach { part, joint });
    } else if is_copied {
        opened
            .session
            .change("own material", |state| state.own_material(surface));
        opened.session.end_change();
    } else if !is_same {
        opened.session.change("surface", |state| {
            state.document.surfaces[surface] = Arc::new(changed);
        });
    }
}
