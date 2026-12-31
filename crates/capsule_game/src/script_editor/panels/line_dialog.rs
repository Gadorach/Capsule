use egui::{Id, Key, Modal, TextEdit, Ui};

use crate::interface::InterfaceTexts;
use crate::panel_look::PanelStyle;

const WIDTH: f32 = 90.0;

/// Asks to which line the player goes.
#[derive(Debug, Clone, Default)]
pub struct LineDialog {
    written: String,
}

/// What the player has said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineAnswer {
    /// Go to a line, the first one being 0.
    Go(usize),
    /// Stay there.
    Leave,
}

impl LineDialog {
    /// Draws the question.
    pub fn show(&mut self, ui: &Ui, texts: &InterfaceTexts) -> Option<LineAnswer> {
        let modal = Modal::new(Id::unique("line")).frame(PanelStyle::frame());
        let response = modal.show(ui.ctx(), |ui| {
            ui.horizontal(|ui| {
                ui.label(texts.interface("line"));
                let field = TextEdit::singleline(&mut self.written).desired_width(WIDTH);
                ui.add(field).request_focus();
            });
            let enters = ui.input(|input| input.key_pressed(Key::Enter));
            enters.then(|| {
                let line = self.written.trim().parse::<usize>();
                line.map_or(LineAnswer::Leave, |line| LineAnswer::Go(line.saturating_sub(1)))
            })
        });
        let is_left = response.should_close().then_some(LineAnswer::Leave);
        response.inner.or(is_left)
    }
}
