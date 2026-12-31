use std::collections::BTreeMap;

use capsule_modelling::operation::MeshOperation;
use capsule_modelling::operation::dressing::{AssignWeight, SmoothWeights};
use capsule_modelling::outline::OutlineNode;
use capsule_modelling::session::EditOperation;
use egui::{Button, ComboBox, Grid, RichText, ScrollArea, Slider, SliderClamping, Ui};

use super::NodeLabels;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;

const NAME_WIDTH: f32 = 130.0;
/// Largest share of the width that the names have.
const NAME_SHARE: f32 = 0.42;
const SLIDER_WIDTHS: [f32; 2] = [24.0, 110.0];
/// Width of the number after a slider, with the space around it.
const NUMBER_WIDTH: f32 = 64.0;

/// The joints that carry what is selected of the geometry.
#[derive(Debug, Clone, Copy)]
pub struct WeightsPanel<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
}

impl WeightsPanel<'_> {
    /// Draws the share of each joint, which can be changed, and what gives a share to another one.
    pub fn show(&self, ui: &mut Ui, opened: &mut OpenedModel) {
        let Some((work, mesh)) = opened.session.state().mesh() else {
            return;
        };
        let part = work.part;
        let count = work.selection.vertices.len();
        let mut shares: BTreeMap<u16, f32> = BTreeMap::new();
        for vertex in work
            .selection
            .vertices
            .iter()
            .filter_map(|vertex| mesh.vertices.get(*vertex))
        {
            for (joint, share) in vertex.weights.shares() {
                *shares.entry(joint).or_default() += share / count as f32;
            }
        }
        let counts = [
            ("vertices", work.selection.vertices.len(), mesh.vertices.len()),
            ("edges", work.selection.edges.len(), opened.sight().edges.len()),
            ("faces", work.selection.faces.len(), mesh.faces.len()),
        ];
        Grid::new("counts").num_columns(2).show(ui, |ui| {
            for (title, selected, all) in counts {
                ui.weak(self.texts.interface(title));
                ui.label(format!("{selected} / {all}"));
                ui.end_row();
            }
        });
        ui.label(RichText::new(self.texts.interface("weights")).strong());
        let labels = NodeLabels {
            texts: self.texts,
            document: opened.document(),
        };
        let name = |joint: u16| {
            labels.node(OutlineNode::Joint {
                part,
                joint: usize::from(joint),
            })
        };
        let room = ui.available_width();
        let name_width = NAME_WIDTH.min(room * NAME_SHARE);
        let [narrowest, widest] = SLIDER_WIDTHS;
        ui.spacing_mut().slider_width = (room - name_width - NUMBER_WIDTH).clamp(narrowest, widest);
        let mut looked_at = opened.weighted_joint();
        let mut assigned = None;
        for (joint, share) in &shares {
            ui.horizontal(|ui| {
                let button = Button::selectable(looked_at == Some(*joint), name(*joint));
                let size = [name_width, ui.spacing().interact_size.y];
                if ui.add_sized(size, button.truncate()).clicked() {
                    looked_at = Some(*joint);
                }
                let mut weight = *share;
                let slider = Slider::new(&mut weight, 0.0..=1.0).max_decimals(2);
                // The share keeps all of its digits until the player moves it.
                if ui.add(slider.clamping(SliderClamping::Edits)).changed() {
                    assigned = Some(AssignWeight {
                        joint: *joint,
                        weight,
                    });
                }
            });
        }
        let joints = opened
            .document()
            .parts
            .get(part)
            .map_or(0, |part| part.joints.len());
        ui.horizontal(|ui| {
            let list = ComboBox::from_id_salt("weighted joint").width(name_width);
            let shown = looked_at.map(name).unwrap_or_default();
            list.selected_text(shown).show_ui(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for joint in (0..joints).filter_map(|joint| u16::try_from(joint).ok()) {
                        ui.selectable_value(&mut looked_at, Some(joint), name(joint));
                    }
                });
            });
            let is_possible = count > 0 && looked_at.is_some();
            if ui
                .add_enabled(is_possible, Button::new(self.texts.interface("attach")))
                .clicked()
                && let Some(joint) = looked_at
            {
                assigned = Some(AssignWeight { joint, weight: 1.0 });
            }
        });
        let smooth = Button::new(self.texts.interface("smooth_weights"));
        let is_smoothed = ui.add_enabled(count > 0, smooth).clicked();
        opened.look_at_weights(looked_at);
        if let Some(assign) = assigned {
            self.assign(opened, assign);
        } else if is_smoothed {
            let smooth = MeshOperation::SmoothWeights(SmoothWeights::default());
            opened.operate(EditOperation::Geometry(smooth));
        }
    }

    /// Gives a share to a joint, a slider that goes on changing the same one being a single change.
    fn assign(&self, opened: &mut OpenedModel, assign: AssignWeight) {
        let operation = EditOperation::Geometry(MeshOperation::AssignWeight(assign));
        let is_same = matches!(
            opened.session.last(),
            Some(EditOperation::Geometry(MeshOperation::AssignWeight(last))) if last.joint == assign.joint
        );
        if is_same {
            let adjusted = opened.session.adjust(operation);
            opened.follow_result(adjusted);
        } else {
            opened.operate(operation);
        }
    }
}
