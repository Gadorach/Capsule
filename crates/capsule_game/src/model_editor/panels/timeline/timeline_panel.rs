use egui::Ui;

use super::key_sheet::KeySheet;
use super::movement_controls::MovementControls;
use crate::interface::InterfaceTexts;
use crate::model_editor::opened::OpenedModel;
use crate::model_editor::work::WorkCommand;

/// The movement of the model, the frame it has reached and its keys.
#[derive(Debug, Clone, Default)]
pub struct TimelinePanel {
    controls: MovementControls,
    sheet: KeySheet,
}

impl TimelinePanel {
    /// Draws what chooses, plays and changes the movement, and tells what the player asks for.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        texts: &InterfaceTexts,
        opened: &mut OpenedModel,
    ) -> Option<WorkCommand> {
        ui.horizontal(|ui| self.controls.show(ui, texts, opened));
        self.sheet.show(ui, texts, opened)
    }

    /// Whether keys follow the mouse.
    pub const fn is_busy(&self) -> bool {
        self.sheet.is_busy()
    }

    /// Stops what is being done without keeping it, and tells whether something was.
    pub fn cancel(&mut self, opened: &mut OpenedModel) -> bool {
        self.sheet.cancel(opened)
    }
}
