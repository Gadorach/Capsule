use egui::{Align, Button, Layout, Ui};
use rhai::Dynamic;

use super::{FunctionList, ProblemList};
use crate::interface::InterfaceTexts;
use crate::script_editor::code::CodeView;
use crate::script_editor::document::{ScriptDocument, ScriptPlace};
use crate::script_editor::trial::{ConsoleView, MemoryView, TrialLog};

/// A part of what is told under the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BottomPage {
    /// What is wrong.
    #[default]
    Problems,
    /// What the scripts have written.
    Console,
    /// What the screen that was tried remembered.
    Memory,
    /// The functions that can be called.
    Functions,
}

/// What is told under the text of the scripts.
#[derive(Debug, Clone, Default)]
pub struct BottomPanel {
    /// The part that is shown, if there is one.
    pub page: Option<BottomPage>,
    functions: FunctionList,
}

/// What the panel tells.
#[derive(Debug, Clone, Copy)]
pub struct BottomView<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The scripts that are open.
    pub documents: &'a [ScriptDocument],
    /// What became of those that were tried.
    pub log: &'a TrialLog,
    /// What is known about the one that is shown.
    pub code: CodeView<'a>,
}

/// What the player does with the panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BottomRequest {
    /// Go to a place.
    Go(ScriptPlace),
    /// Forget what the scripts have written.
    Clear,
}

impl BottomPanel {
    /// Draws the names of the parts, which open and close them.
    pub fn show_titles(&mut self, ui: &mut Ui, view: &BottomView) -> Option<BottomRequest> {
        let problems = view.problems().count();
        let lines = view.log.lines.len();
        let titles = [
            (BottomPage::Problems, "problems", problems),
            (BottomPage::Console, "console", lines),
            (BottomPage::Memory, "memory", 0),
            (BottomPage::Functions, "functions", 0),
        ];
        let mut request = None;
        ui.horizontal(|ui| {
            for (page, title, count) in titles {
                let title = view.texts.interface(title);
                let title = match count {
                    0 => title.to_owned(),
                    count => format!("{title} ({count})"),
                };
                let is_shown = self.page == Some(page);
                if ui.add(Button::selectable(is_shown, title)).clicked() {
                    self.page = (!is_shown).then_some(page);
                }
            }
            if self.page == Some(BottomPage::Console) && lines > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let clear = ui.button(view.texts.interface("clear"));
                    request = clear.clicked().then_some(BottomRequest::Clear);
                });
            }
        });
        request
    }

    /// Draws the part that is open.
    pub fn show_page(&mut self, ui: &mut Ui, view: &BottomView) -> Option<BottomRequest> {
        let texts = view.texts;
        match self.page? {
            BottomPage::Problems => return view.problems().show(ui).map(BottomRequest::Go),
            BottomPage::Console => {
                let lines = &view.log.lines;
                ConsoleView { texts, lines }.show(ui);
            }
            BottomPage::Memory => {
                let memory: Option<&Dynamic> = view.log.memory.as_ref();
                MemoryView { texts, memory }.show(ui);
            }
            BottomPage::Functions => self.functions.show(ui, texts, view.code),
        }
        None
    }
}

impl<'a> BottomView<'a> {
    fn problems(&self) -> ProblemList<'a> {
        ProblemList {
            texts: self.texts,
            documents: self.documents,
            failure: self.log.failure.as_ref(),
        }
    }
}
