use egui::{Button, Id, Modal, RichText, Ui};

use super::PanelStyle;
use crate::interface::InterfaceTexts;

const CORNER: f32 = 6.0;
const TITLE_SIZE: f32 = 16.0;
/// Height of the buttons, in heights of the usual ones.
const BUTTON_HEIGHT: f32 = 1.3;

/// Asks something that the player has to answer before anything else.
#[derive(Debug, Clone, Copy)]
pub struct QuestionDialog<'a, Answer> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Name of the text of the question.
    pub title: &'a str,
    /// What the question is about.
    pub name: &'a str,
    /// The answers with the names of their texts, in their order on the screen, the first one having the keys.
    pub answers: &'a [(Answer, &'a str)],
    /// The answer of a player who leaves the question.
    pub otherwise: Answer,
}

impl<Answer: Copy> QuestionDialog<'_, Answer> {
    /// Draws the question, and gives the answer once there is one.
    pub fn show(&self, ui: &Ui) -> Option<Answer> {
        let frame = PanelStyle::frame().corner_radius(CORNER);
        let modal = Modal::new(Id::unique("question")).frame(frame.inner_margin(TITLE_SIZE));
        let response = modal.show(ui.ctx(), |ui| {
            let title = self.texts.interface(self.title);
            ui.label(RichText::new(title).size(TITLE_SIZE).strong());
            ui.weak(self.name);
            ui.add_space(TITLE_SIZE);
            ui.horizontal(|ui| {
                let height = ui.spacing().interact_size.y * BUTTON_HEIGHT;
                let mut answer = None;
                for (position, (own, title)) in self.answers.iter().enumerate() {
                    let button = Button::new(self.texts.interface(title)).min_size([0.0, height].into());
                    let button = ui.add(button);
                    if position == 0 && ui.memory(|memory| memory.focused().is_none()) {
                        button.request_focus();
                    }
                    if button.clicked() {
                        answer = Some(*own);
                    }
                }
                answer
            })
            .inner
        });
        let is_left = response.should_close();
        response.inner.or(is_left.then_some(self.otherwise))
    }
}
