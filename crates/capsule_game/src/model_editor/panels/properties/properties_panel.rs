use capsule_modelling::outline::OutlineNode;
use egui::{RichText, ScrollArea, Ui};

use super::joint_properties::show_joint;
use super::material_properties::show_material;
use super::model_properties::show_model;
use super::surface_properties::show_surface;
use super::texture_properties::show_texture;
use crate::interface::InterfaceTexts;
use crate::model_editor::files::OpenedQuestion;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::panels::{NodeLabels, WeightsPanel};
use crate::model_editor::work::WorkTools;

const TITLE_SPACE: f32 = 6.0;

/// What is known of what is selected, which the player can change.
#[derive(Debug, Clone, Copy)]
pub struct PropertiesPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// What the player works with.
    pub tools: &'a WorkTools,
}

impl PropertiesPanel<'_> {
    /// Draws the properties of what is selected, or of the whole model, and tells which file they need.
    pub fn show(&self, ui: &mut Ui, opened: &mut OpenedModel) -> Option<OpenedQuestion> {
        ui.add_space(TITLE_SPACE);
        let shaped = opened.session.state().mesh().map(|(work, _)| work.part);
        let node = shaped.map(OutlineNode::Part).or(opened.selected());
        let labels = NodeLabels {
            texts: self.texts,
            document: opened.document(),
        };
        let title = node.map_or_else(|| opened.name.clone(), |node| labels.node(node));
        ui.label(RichText::new(title).strong());
        let list = ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt(("properties", node));
        let texts = self.texts;
        let list = list.show(ui, |ui| {
            if shaped.is_some() {
                WeightsPanel { texts }.show(ui, opened);
                return None;
            }
            match node {
                None => show_model(ui, texts, opened, None),
                Some(OutlineNode::Part(part)) => show_model(ui, texts, opened, Some(part)),
                Some(OutlineNode::Joint { part, joint }) => {
                    show_joint(ui, texts, opened, self.tools, [part, joint]);
                }
                Some(OutlineNode::Surface(surface)) => show_surface(ui, texts, opened, surface),
                Some(OutlineNode::Material { material, .. }) => {
                    return show_material(ui, texts, opened, material);
                }
                Some(OutlineNode::Texture { texture, .. }) => {
                    return show_texture(ui, texts, opened, texture);
                }
            }
            None
        });
        list.inner
    }
}
