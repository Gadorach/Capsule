use egui::Ui;

use super::{QuestionDialog, UnsavedAnswer};
use crate::interface::InterfaceTexts;

/// The answers, in their order on the screen.
const ANSWERS: [(UnsavedAnswer, &str); 3] = [
    (UnsavedAnswer::Save, "save"),
    (UnsavedAnswer::Discard, "discard"),
    (UnsavedAnswer::Stay, "stay"),
];

/// Asks what to do with changes before they are lost.
#[derive(Debug, Clone, Copy)]
pub struct UnsavedDialog<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Name of what has changed.
    pub name: &'a str,
}

impl UnsavedDialog<'_> {
    /// Draws the question, and gives the answer once there is one.
    pub fn show(&self, ui: &Ui) -> Option<UnsavedAnswer> {
        let question = QuestionDialog {
            texts: self.texts,
            title: "not_saved",
            name: self.name,
            answers: &ANSWERS,
            otherwise: UnsavedAnswer::Stay,
        };
        question.show(ui)
    }
}
