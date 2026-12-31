use capsule_script::help::{FunctionHelp, FunctionOrigin};
use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, RichText, Ui, WidgetText};

use crate::interface::InterfaceTexts;

const SIZE: f32 = 12.0;
/// How many functions of the same name are told.
const TOLD_FUNCTIONS: usize = 4;
/// How many lines of a comment are told.
const TOLD_LINES: usize = 6;

/// What to know about the functions of a name.
#[derive(Debug, Clone, Copy)]
pub struct HelpText<'a> {
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// The functions.
    pub functions: &'a [FunctionHelp],
}

impl HelpText<'_> {
    /// Writes how they are called and what they do.
    pub fn show(&self, ui: &mut Ui) {
        for (position, function) in self.functions.iter().take(TOLD_FUNCTIONS).enumerate() {
            ui.label(Self::signature(ui, function, None));
            // The functions of a name often do the same thing with other types.
            let next = self
                .functions
                .get(position + 1)
                .filter(|_| position + 1 < TOLD_FUNCTIONS);
            if !function.comment.is_empty() && next.is_none_or(|next| next.comment != function.comment) {
                let lines: Vec<_> = function.comment.lines().take(TOLD_LINES).collect();
                ui.label(RichText::new(lines.join("\n")).size(SIZE));
            }
        }
        if let Some(origin) = self.functions.first().and_then(|first| self.origin(first)) {
            ui.weak(origin);
        }
    }

    /// How a function is called, one of what it is given being shown.
    pub fn signature(ui: &Ui, function: &FunctionHelp, given: Option<usize>) -> WidgetText {
        let (text, places) = function.signature();
        let shown = given.and_then(|given| places.get(given).cloned());
        let shown = shown.unwrap_or(text.len()..text.len());
        let (plain, strong) = (ui.visuals().text_color(), ui.visuals().warn_fg_color);
        let format = |colour| TextFormat::simple(FontId::monospace(SIZE), colour);
        let mut job = LayoutJob::default();
        job.append(&text[..shown.start], 0.0, format(plain));
        job.append(&text[shown.clone()], 0.0, format(strong));
        job.append(&text[shown.end..], 0.0, format(plain));
        job.into()
    }

    /// Who gives a function, when it is not the script itself.
    fn origin<'a>(&'a self, function: &'a FunctionHelp) -> Option<&'a str> {
        match &function.origin {
            FunctionOrigin::Own => None,
            FunctionOrigin::Shared(script) => Some(script.as_str()),
            FunctionOrigin::Game => Some(self.texts.interface("game")),
            FunctionOrigin::Language => Some("Rhai"),
        }
    }
}
