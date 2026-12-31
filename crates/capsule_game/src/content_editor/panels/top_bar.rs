use egui::{Button, Ui};

use crate::interface::InterfaceTexts;

/// What is over the lists and the forms.
#[derive(Debug, Clone, Copy)]
pub struct TopBar<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// Whether there is a step to undo.
    pub can_undo: bool,
    /// Whether there is a step to do again.
    pub can_redo: bool,
    /// Whether the files of the mod have everything.
    pub is_saved: bool,
    /// Whether the definition that is shown can be tried.
    pub can_try: bool,
    /// Whether the game shows the definition beside its fields.
    pub is_previewed: bool,
}

/// What the player asks there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopBarRequest {
    /// Undo the last step.
    Undo,
    /// Do again the last step that was undone.
    Redo,
    /// Write the files of the mod.
    Save,
    /// Play with the definition that is shown.
    Try,
    /// Show the definition beside its fields, or stop showing it.
    Preview,
}

impl TopBar<'_> {
    /// Height of the bar.
    pub const HEIGHT: f32 = 40.0;

    /// Draws the bar.
    pub fn show(&self, ui: &mut Ui) -> Option<TopBarRequest> {
        let texts = self.texts;
        let buttons = [
            ("undo", self.can_undo, TopBarRequest::Undo),
            ("redo", self.can_redo, TopBarRequest::Redo),
        ];
        let mut request = None;
        ui.horizontal_centered(|ui| {
            for (name, is_there, asked) in buttons {
                let button = Button::new(texts.interface(name));
                if ui.add_enabled(is_there, button).clicked() {
                    request = Some(asked);
                }
            }
            let save = Button::new(texts.interface("save"));
            if ui.add_enabled(!self.is_saved, save).clicked() {
                request = Some(TopBarRequest::Save);
            }
            let attempt = Button::new(texts.interface("try"));
            if ui.add_enabled(self.can_try, attempt).clicked() {
                request = Some(TopBarRequest::Try);
            }
            if ui
                .selectable_label(self.is_previewed, texts.interface("preview"))
                .clicked()
            {
                request = Some(TopBarRequest::Preview);
            }
        });
        request
    }
}
