use egui::{Area, Frame, Id, Key, Order, Pos2, Ui};

use super::{MenuSubject, WorkCommand, WorkMenu, show_entries};
use crate::interface::InterfaceTexts;

/// Least width of a list of commands.
const LEAST_WIDTH: f32 = 150.0;
/// How far from the mouse the list starts, so that it is over its first line.
const OFFSET: f32 = 10.0;

/// A list of commands that is open where the mouse was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuickMenu {
    /// The list.
    pub menu: WorkMenu,
    /// Where the mouse was.
    pub place: Pos2,
}

impl QuickMenu {
    /// Draws the list, and tells what the player has chosen: a command, or to close it.
    pub fn show(&self, ui: &Ui, texts: &InterfaceTexts, subject: MenuSubject) -> Option<Option<WorkCommand>> {
        let area = Area::new(Id::unique("quick menu"))
            .order(Order::Foreground)
            .fixed_pos(self.place - egui::Vec2::splat(OFFSET))
            .constrain_to(ui.ctx().content_rect());
        let shown = area.show(ui.ctx(), |ui| {
            let frame = Frame::menu(ui.style());
            let frame = frame.show(ui, |ui| {
                ui.set_min_width(LEAST_WIDTH);
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    ui.weak(texts.interface(WorkCommand::Open(self.menu).title()));
                    show_entries(ui, texts, self.menu, subject)
                })
                .inner
            });
            frame.inner
        });
        if let Some(command) = shown.inner {
            return Some(Some(command));
        }
        let is_left = ui.input(|input| input.key_pressed(Key::Escape))
            || (shown.response.clicked_elsewhere() && !ui.ctx().any_popup_open());
        is_left.then_some(None)
    }
}
