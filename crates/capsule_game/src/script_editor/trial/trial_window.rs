use capsule_content::definition::common::DefinitionId;
use egui::{Align2, CollapsingHeader, Context, Id, RichText, Window, vec2};
use rhai::Dynamic;

use super::{ConsoleView, MemoryView, TrialLog};
use crate::interface::InterfaceTexts;
use crate::panel_look::PanelStyle;

const WIDTH: f32 = 260.0;
const MARGIN: f32 = 12.0;
const PART_HEIGHT: f32 = 200.0;

/// What is over the game while the scripts are tried.
#[derive(Debug, Clone, Copy)]
pub struct TrialWindow<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The screen that is shown.
    pub screen: Option<&'a DefinitionId>,
    /// What its script calls `this`.
    pub memory: Option<&'a Dynamic>,
    /// What the scripts have written.
    pub log: &'a TrialLog,
}

/// What the player asks there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialRequest {
    /// Go back to the scripts.
    End,
    /// Start again.
    Restart,
}

impl TrialWindow<'_> {
    /// Draws the window, which the player can put elsewhere.
    pub fn show(&self, context: &Context) -> Option<TrialRequest> {
        let texts = self.texts;
        let window = Window::new(texts.interface("trial"))
            .id(Id::unique("script trial"))
            .title_bar(false)
            .frame(PanelStyle::frame())
            .pivot(Align2::RIGHT_TOP)
            .default_pos(context.content_rect().right_top() + vec2(-MARGIN, MARGIN))
            .default_width(WIDTH)
            .resizable(true);
        let shown = window.show(context, |ui| {
            let mut request = None;
            ui.horizontal(|ui| {
                if ui.button(texts.interface("code")).clicked() {
                    request = Some(TrialRequest::End);
                }
                if ui.button(texts.interface("start_again")).clicked() {
                    request = Some(TrialRequest::Restart);
                }
                match self.screen {
                    Some(screen) => ui.label(RichText::new(screen.as_str()).weak()),
                    None => ui.spinner(),
                }
            });
            CollapsingHeader::new(texts.interface("console")).show(ui, |ui| {
                ui.set_max_height(PART_HEIGHT);
                let lines = &self.log.lines;
                ConsoleView { texts, lines }.show(ui);
            });
            CollapsingHeader::new(texts.interface("memory")).show(ui, |ui| {
                ui.set_max_height(PART_HEIGHT);
                let memory = self.memory;
                MemoryView { texts, memory }.show(ui);
            });
            request
        });
        shown?.inner?
    }
}
