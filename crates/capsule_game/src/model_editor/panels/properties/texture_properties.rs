use std::sync::Arc;

use egui::{Image, Ui, vec2};

use super::property_rows::PropertyRows;
use crate::interface::InterfaceTexts;
use crate::model_editor::files::OpenedQuestion;
use crate::model_editor::opened::OpenedModel;

const IMAGE_HEIGHT: f32 = 150.0;

/// Draws an image of the model, and changes it, telling which file it needs.
pub(super) fn show_texture(
    ui: &mut Ui,
    texts: &InterfaceTexts,
    opened: &mut OpenedModel,
    position: usize,
) -> Option<OpenedQuestion> {
    let shown = opened.document().textures.get(position)?.clone();
    let mut name = shown.name.clone();
    PropertyRows::show(ui, texts, "texture properties", |rows| {
        rows.name(&mut name);
        rows.text("size", format!("{} x {}", shown.image.width, shown.image.height));
    });
    if name != shown.name {
        opened.session.change("image name", |state| {
            Arc::make_mut(&mut state.document.textures[position]).name = name;
        });
    }
    show_image(ui, opened, position);
    ui.horizontal(|ui| {
        let export = ui.button(texts.interface("export")).clicked();
        let replace = ui.button(texts.interface("replace")).clicked();
        match (export, replace) {
            (true, _) => Some(OpenedQuestion::Copy(position)),
            (_, true) => Some(OpenedQuestion::Replacement(position)),
            _ => None,
        }
    })
    .inner
}

/// Shows an image of the model, as large as there is room for it.
pub(super) fn show_image(ui: &mut Ui, opened: &mut OpenedModel, position: usize) {
    if let Some(texture) = opened.session.document().textures.get(position) {
        let handle = opened.textures.get(ui.ctx(), position, texture);
        let room = vec2(ui.available_width(), IMAGE_HEIGHT);
        ui.add(
            Image::from_texture(handle)
                .fit_to_exact_size(room)
                .maintain_aspect_ratio(true),
        );
    }
}
