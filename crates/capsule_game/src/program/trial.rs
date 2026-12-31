use capsule_content::definition::common::DefinitionId;
use egui::{Align2, Area, Id, Ui, Vec2};

use super::playing::Playing;

/// What the program goes back to once the player has tried something.
#[derive(Debug)]
pub(super) struct Trial {
    /// The game as it was.
    pub(super) kept: Box<Playing>,
    /// The screens that end the trial instead of being shown.
    pub(super) ends_at: Vec<DefinitionId>,
}

impl Trial {
    /// Shows over a picture that may be black that what is tried is being loaded.
    pub(super) fn show_loading(ui: &Ui) {
        Area::new(Id::unique("content trial"))
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .interactable(false)
            .show(ui.ctx(), Ui::spinner);
    }
}
