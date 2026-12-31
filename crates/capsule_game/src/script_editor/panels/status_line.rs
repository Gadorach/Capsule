use capsule_script::completion::CallHelp;
use capsule_script::help::FunctionHelp;
use egui::{Align, Button, Label, Layout, RichText, Ui};

use crate::interface::InterfaceTexts;
use crate::script_editor::code::HelpText;
use crate::script_editor::document::ScriptDocument;

/// What is under the text of a script.
#[derive(Debug, Clone, Copy)]
pub struct StatusLine<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The script.
    pub document: &'a ScriptDocument,
    /// The function that is being given something.
    pub call: Option<&'a CallHelp>,
}

impl StatusLine<'_> {
    /// Draws the line, and tells whether the player wants to go to another line of the script.
    pub fn show(&self, ui: &mut Ui) -> bool {
        let document = self.document;
        let (line, column) = document.reading.place(&document.text, document.selection.cursor);
        let mut asks_line = false;
        ui.horizontal(|ui| {
            if let Some(call) = self.call
                && let Some(function) = called(call)
            {
                let is_after = function.is_of_value() && function.parameters.len() > call.index + 1;
                let given = call.index + usize::from(is_after);
                ui.add(Label::new(HelpText::signature(ui, function, Some(given))).truncate());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let place = format!("{} {}:{}", self.texts.interface("line"), line + 1, column + 1);
                let place = Button::new(RichText::new(place).weak()).frame(false);
                asks_line = ui.add(place).on_hover_text("Ctrl+G").clicked();
            });
        });
        asks_line
    }
}

/// The function of a call that has room for what is being written, or the first one.
fn called(call: &CallHelp) -> Option<&FunctionHelp> {
    let mut functions = call.functions.iter();
    let fits = |function: &&FunctionHelp| {
        let before = usize::from(function.is_of_value());
        function.parameters.len() > call.index + before
    };
    functions.find(fits).or_else(|| call.functions.first())
}
