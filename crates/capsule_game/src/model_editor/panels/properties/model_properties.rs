use capsule_model::mesh::CORNERS_PER_TRIANGLE;
use capsule_modelling::outline::OutlineNode;
use egui::Ui;

use super::property_rows::PropertyRows;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;

/// How much there is in a part, or in the whole model.
pub(super) fn show_model(ui: &mut Ui, texts: &InterfaceTexts, opened: &OpenedModel, part: Option<usize>) {
    let document = opened.document();
    let meshes = &opened.assembly().meshes;
    let surfaces: Vec<_> = match part {
        Some(part) => opened.surfaces_of(OutlineNode::Part(part)).collect(),
        None => (0..meshes.len())
            .filter(|surface| !document.surfaces[*surface].is_removed)
            .collect(),
    };
    let those = surfaces.iter().filter_map(|surface| meshes.get(*surface));
    let vertices: usize = those.clone().map(|mesh| mesh.vertices.len()).sum();
    let corners: usize = those.map(|mesh| mesh.indices.len()).sum();
    let parts = document.parts.iter().enumerate();
    let parts = parts.filter(|(position, _)| part.is_none_or(|part| part == *position));
    let joints = parts
        .flat_map(|(_, part)| &part.joints)
        .filter(|joint| !joint.is_removed);
    PropertyRows::show(ui, texts, "model properties", |rows| {
        rows.text("joints", joints.count());
        rows.text("surfaces", surfaces.len());
        rows.text("vertices", vertices);
        rows.text("triangles", corners / CORNERS_PER_TRIANGLE);
        if part.is_none() {
            rows.text("file", opened.file.file_name());
            rows.text("materials", document.materials.len());
            rows.text("images", document.textures.len());
            rows.text("movements", document.movements.len());
        }
    });
}
