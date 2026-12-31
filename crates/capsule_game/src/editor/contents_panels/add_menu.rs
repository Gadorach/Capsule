use capsule_content::asset::AssetReference;
use egui::{Id, Ui};

use super::ContentsTools;
use crate::panel_look::{SearchedChoice, writing_menu};

/// Something the player adds to the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddRequest {
    /// A picture of the computer.
    Picture,
    /// A model of the computer.
    Model,
    /// Something written.
    Text,
    /// A borg.
    Borg,
    /// A layer.
    Layer,
    /// A piece of a file of the game.
    Piece(AssetReference),
}

impl ContentsTools<'_> {
    /// Draws the menu of what can be added, the files among which `is_own` tells those of the screen coming first.
    pub fn add_menu(&self, ui: &mut Ui, is_own: impl Fn(&AssetReference) -> bool) -> Option<AddRequest> {
        let texts = self.texts;
        writing_menu(ui, texts.interface("add"), |ui| {
            let simple = [
                ("text", AddRequest::Text),
                ("borg", AddRequest::Borg),
                ("picture", AddRequest::Picture),
                ("model", AddRequest::Model),
                ("layer", AddRequest::Layer),
            ];
            for (title, request) in simple {
                if ui.button(texts.interface(title)).clicked() {
                    ui.close();
                    return Some(request);
                }
            }
            ui.separator();
            ui.weak(texts.interface("of_a_file"));
            let (own, others): (Vec<_>, Vec<_>) = self
                .things
                .files
                .iter()
                .cloned()
                .partition(|(file, _)| is_own(file));
            let files: Vec<_> = own.into_iter().chain(others).collect();
            let list = SearchedChoice {
                options: &files,
                hint: texts.interface("search"),
            };
            list.list(ui, Id::unique("added file"), None)
                .map(AddRequest::Piece)
        })
        .flatten()
    }
}
