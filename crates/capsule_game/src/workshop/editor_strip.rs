use egui::{Align, Button, Layout, RichText, TextEdit, Ui};

use super::EditorTab;
use crate::interface::InterfaceTexts;
use crate::panel_look::writing_menu;

const NAME_WIDTH: f32 = 150.0;

/// What is over every editor: the way to the others, the mod that receives what is written, and the way out.
#[derive(Debug, Clone, Copy)]
pub struct EditorStrip<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The editor that is shown.
    pub tab: EditorTab,
    /// Whether there is a screen to edit under the window.
    pub has_screen: bool,
    /// Names of the mods of the player.
    pub receivers: &'a [String],
    /// The one that receives what is written.
    pub receiver: &'a str,
    /// Whether another one can receive it, nothing being left to write.
    pub is_free: bool,
    /// Whether the game reads something.
    pub is_loading: bool,
}

/// What the player asks there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StripRequest {
    /// Show an editor.
    Turn(EditorTab),
    /// Write into the mod that has a name.
    Receive(String),
    /// Leave the editors.
    Close,
}

impl EditorStrip<'_> {
    /// Draws the strip, `name` being the one of a new mod while it is written.
    pub fn show(&self, ui: &mut Ui, name: &mut String) -> Option<StripRequest> {
        let texts = self.texts;
        let mut request = None;
        ui.horizontal_centered(|ui| {
            for (tab, title) in EditorTab::ALL {
                let title =
                    Button::selectable(tab == self.tab, RichText::new(texts.interface(title)).strong());
                let is_there = tab != EditorTab::Screens || self.has_screen;
                if ui.add_enabled(is_there, title).clicked() && tab != self.tab {
                    request = Some(StripRequest::Turn(tab));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(texts.interface("close")).clicked() {
                    request = Some(StripRequest::Close);
                }
                let chosen = ui.add_enabled_ui(self.is_free, |ui| {
                    writing_menu(ui, self.receiver, |ui| self.show_receivers(ui, name))
                });
                let chosen = chosen.inner.flatten().map(StripRequest::Receive);
                request = request.take().or(chosen);
                ui.weak(texts.interface("mod"));
                if self.is_loading {
                    ui.spinner();
                }
            });
        });
        request
    }

    /// The mods of the player, and a new one.
    fn show_receivers(&self, ui: &mut Ui, name: &mut String) -> Option<String> {
        let mut chosen = None;
        for receiver in self.receivers {
            if ui.selectable_label(receiver == self.receiver, receiver).clicked() {
                chosen = Some(receiver.clone());
            }
        }
        ui.separator();
        ui.horizontal(|ui| {
            let hint = self.texts.interface("new_mod");
            ui.add(
                TextEdit::singleline(name)
                    .hint_text(hint)
                    .desired_width(NAME_WIDTH),
            );
            let is_named = !name.trim().is_empty();
            let create = Button::new(self.texts.interface("create"));
            if ui.add_enabled(is_named, create).clicked() {
                chosen = Some(std::mem::take(name));
            }
        });
        if chosen.is_some() {
            ui.close();
        }
        chosen
    }
}
