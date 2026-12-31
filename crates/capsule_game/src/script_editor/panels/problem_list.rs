use egui::{Atom, Button, RichText, ScrollArea, Ui, vec2};

use crate::interface::InterfaceTexts;
use crate::script_editor::document::{ScriptDocument, ScriptPlace};
use crate::script_editor::trial::RunFailure;

/// What is wrong in the scripts.
#[derive(Debug, Clone, Copy)]
pub(super) struct ProblemList<'a> {
    /// The texts of the editor.
    pub(super) texts: &'a InterfaceTexts,
    /// The scripts that are open.
    pub(super) documents: &'a [ScriptDocument],
    /// Why the scripts that were tried have stopped.
    pub(super) failure: Option<&'a RunFailure>,
}

impl ProblemList<'_> {
    /// How many things are wrong.
    pub(super) fn count(&self) -> usize {
        let faults = self.documents.iter().filter(|document| document.fault.is_some());
        faults.count() + usize::from(self.failure.is_some())
    }

    /// Draws the list, and gives the place the player goes to.
    pub(super) fn show(&self, ui: &mut Ui) -> Option<ScriptPlace> {
        if self.count() == 0 {
            ui.weak(self.texts.interface("nothing"));
            return None;
        }
        let mut chosen = None;
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt("problems")
            .show(ui, |ui| {
                for document in self.documents {
                    let Some(fault) = &document.fault else {
                        continue;
                    };
                    let place = ScriptPlace {
                        key: document.key.clone(),
                        letter: fault.place().map(|step| [step.line, step.column]),
                    };
                    if show_place(ui, &place, None, &fault.message) {
                        chosen = Some(place);
                    }
                }
                let Some(failure) = self.failure else {
                    return;
                };
                let Some((last, before)) = failure.steps.split_last() else {
                    ui.colored_label(ui.visuals().error_fg_color, &failure.message);
                    return;
                };
                let last = (last, failure.message.as_str());
                for (step, message) in std::iter::once(last).chain(before.iter().rev().map(|step| (step, "")))
                {
                    if show_place(ui, &step.place, step.function.as_deref(), message) {
                        chosen = Some(step.place.clone());
                    }
                }
            });
        chosen
    }
}

/// Draws a place with what is wrong there, and tells whether the player goes to it.
fn show_place(ui: &mut Ui, place: &ScriptPlace, function: Option<&str>, message: &str) -> bool {
    let line = place
        .letter
        .map_or_else(String::new, |[line, _]| format!(":{}", line + 1));
    let function = function.map_or_else(String::new, |function| format!("  {function}()"));
    let name = RichText::new(format!("{}{line}{function}", place.key.id)).monospace();
    let row = ui.horizontal(|ui| {
        let name = ui.add(Button::new(name).frame_when_inactive(false));
        let message = RichText::new(message).color(ui.visuals().error_fg_color);
        let message = Button::new((message, Atom::grow())).frame(false).truncate();
        let message = ui.add(message.min_size(vec2(ui.available_width(), 0.0)));
        name.clicked() || message.clicked()
    });
    row.inner
}
