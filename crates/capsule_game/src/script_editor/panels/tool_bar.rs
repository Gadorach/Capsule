use capsule_content::definition::common::DefinitionId;
use egui::{Align, Button, ComboBox, Layout, RichText, Ui};

use crate::interface::InterfaceTexts;
use crate::panel_look::SaveNotice;
use crate::script_editor::document::ScriptDocument;

const SCREENS_WIDTH: f32 = 150.0;
const SCREENS_HEIGHT: f32 = 320.0;

/// What is over the scripts.
#[derive(Debug, Clone, Copy)]
pub struct ToolBar<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The script that is shown.
    pub document: Option<&'a ScriptDocument>,
    /// The screens on which it can be tried.
    pub screens: &'a [&'a DefinitionId],
    /// The one on which it is.
    pub screen: Option<&'a DefinitionId>,
    /// Whether what is not the original is shown instead of the text.
    pub shows_difference: bool,
    /// What became of the changes the last time they were written.
    pub notice: Option<&'a SaveNotice>,
}

/// What the player asks there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolBarRequest {
    /// Try the scripts.
    Try,
    /// Try them on another screen.
    Choose(DefinitionId),
    /// Write the script into the mod.
    Save,
    /// Give the script back as it is without the mod.
    Restore,
    /// Remove a script that only the mod has.
    Delete,
    /// Show what is not the original, or the text again.
    Compare,
}

impl ToolBar<'_> {
    /// Draws the bar.
    pub fn show(&self, ui: &mut Ui) -> Option<ToolBarRequest> {
        let texts = self.texts;
        let mut request = None;
        ui.horizontal_centered(|ui| {
            let can_try = self.screen.is_some();
            let title = RichText::new(texts.interface("try")).strong();
            let tried = ui.add_enabled(can_try, Button::new(title)).on_hover_text("F5");
            if tried.clicked() {
                request = Some(ToolBarRequest::Try);
            }
            if let [_, _, ..] = self.screens {
                request = self.choose_screen(ui).or(request.take());
            }
            ui.separator();
            if let Some(document) = self.document {
                let save = Button::new(texts.interface("save"));
                let save = ui.add_enabled(!document.is_saved(), save).on_hover_text("Ctrl+S");
                if save.clicked() {
                    request = Some(ToolBarRequest::Save);
                }
                if document.source.original.is_none() {
                    if ui.button(texts.interface("delete")).clicked() {
                        request = Some(ToolBarRequest::Delete);
                    }
                } else {
                    let is_changed = !document.is_original() || document.source.written.is_some();
                    let restore = Button::new(texts.interface("restore"));
                    if ui.add_enabled(is_changed, restore).clicked() {
                        request = Some(ToolBarRequest::Restore);
                    }
                    let compare = Button::selectable(self.shows_difference, texts.interface("differences"));
                    let is_different = self.shows_difference || !document.reading.changes.is_empty();
                    if ui.add_enabled(is_different, compare).clicked() {
                        request = Some(ToolBarRequest::Compare);
                    }
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(notice) = self.notice {
                    let colour = match notice {
                        SaveNotice::Saved => ui.visuals().weak_text_color(),
                        SaveNotice::Failed(_) => ui.visuals().warn_fg_color,
                    };
                    let text = notice.text(texts);
                    ui.add(egui::Label::new(RichText::new(text).color(colour)).truncate())
                        .on_hover_text(text);
                }
            });
        });
        request
    }

    /// Chooses the screen on which a shared script is tried.
    fn choose_screen(&self, ui: &mut Ui) -> Option<ToolBarRequest> {
        let shown = self.screen.map_or("", DefinitionId::as_str);
        let list = ComboBox::from_id_salt("tried screen")
            .width(SCREENS_WIDTH)
            .height(SCREENS_HEIGHT)
            .selected_text(shown)
            .truncate();
        let chosen = list.show_ui(ui, |ui| {
            let mut chosen = None;
            for screen in self.screens {
                if ui
                    .selectable_label(self.screen == Some(screen), screen.as_str())
                    .clicked()
                {
                    chosen = Some(ToolBarRequest::Choose((*screen).clone()));
                }
            }
            chosen
        });
        chosen.inner?
    }
}
