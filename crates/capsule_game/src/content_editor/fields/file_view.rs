use capsule_content::definition::form::FormFile;
use egui::Ui;

use super::{FieldSpot, FormAnswer, FormView, ValueView, small_icon};
use crate::content_editor::ContentQuestion;
use crate::panel_look::Icon;

/// Position of what is shown in a file of the disc that has several things.
const ENTRY: &str = "entry";

/// What changes the file that a field names.
#[derive(Debug, Clone, Copy)]
pub struct FileView<'a> {
    /// The fields.
    pub view: FormView<'a>,
    /// What the player can bring there.
    pub file: &'a FormFile,
}

impl FileView<'_> {
    /// Draws the name of the file, and what brings one of the player.
    pub fn show(&self, ui: &mut Ui, spot: &FieldSpot, answer: &mut FormAnswer) {
        let named = spot.at(&self.file.place(), spot.field);
        if let Some(value) = named.value() {
            ValueView(self.view).show(ui, &named, value, answer);
            let entry = named.beside(ENTRY);
            if let Some(value) = entry.value() {
                ValueView(self.view).show(ui, &entry, value, answer);
            }
        } else {
            ui.weak(self.view.names.texts.interface("none"));
        }
        if small_icon(ui, Icon::Open, self.view.names.texts.interface("bring_file")) {
            answer.asked = Some(ContentQuestion {
                key: spot.key.clone(),
                place: spot.place.clone(),
                file: self.file.clone(),
                without: spot.field.map(|field| field.without.clone()).unwrap_or_default(),
            });
        }
    }
}
