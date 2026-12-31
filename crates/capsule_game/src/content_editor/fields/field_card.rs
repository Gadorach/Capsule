use egui::collapsing_header::{CollapsingState, paint_default_icon};
use egui::{Align, Label, Layout, Sense, Ui};

use super::{FieldSpot, FormAnswer, FormView};

/// One of several things of a field, which only tells what it is until the player opens it.
#[derive(Debug)]
pub struct FieldCard<'a> {
    /// What draws the fields.
    pub view: FormView<'a>,
    /// Where it is.
    pub spot: &'a FieldSpot<'a>,
    /// What names it.
    pub title: String,
}

impl FieldCard<'_> {
    /// Draws it, with what `show_tools` draws at the end of its line.
    pub fn show(
        self,
        ui: &mut Ui,
        changes: &mut FormAnswer,
        show_tools: impl FnOnce(&mut Ui, &mut FormAnswer),
    ) {
        let id = ui.make_persistent_id((self.spot.key.to_string(), self.spot.place.to_string()));
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, false);
        let header = ui.horizontal(|ui| {
            state.show_toggle_button(ui, paint_default_icon);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                show_tools(ui, changes);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.weak(self.title);
                    let told = Label::new(self.view.describe(self.spot)).truncate();
                    if ui.add(told.sense(Sense::click())).clicked() {
                        state.toggle(ui);
                    }
                });
            });
        });
        state.show_body_indented(&header.response, ui, |ui| {
            if let Some(value) = self.spot.value() {
                self.view.show_value(ui, self.spot, value, changes);
            }
        });
    }
}
