use capsule_script::help::FunctionHelp;
use egui::{ScrollArea, TextEdit, Ui};

use crate::interface::InterfaceTexts;
use crate::script_editor::code::{CodeView, HelpText};

/// How many functions are told at once.
const TOLD_FUNCTIONS: usize = 80;
const SEARCH_WIDTH: f32 = 220.0;

/// The functions that a script can call, and what the player looks for among them.
#[derive(Debug, Clone, Default)]
pub(super) struct FunctionList {
    search: String,
}

impl FunctionList {
    /// Draws the functions, those of the scripts coming first.
    pub(super) fn show(&mut self, ui: &mut Ui, texts: &InterfaceTexts, view: CodeView) {
        let search = TextEdit::singleline(&mut self.search).hint_text(texts.interface("search"));
        ui.add(search.desired_width(SEARCH_WIDTH));
        let wanted = self.search.trim().to_lowercase();
        let scripted = view.family.helps();
        let known = scripted.iter().chain(&view.dictionary.functions);
        let mut found: Vec<_> = known.filter(|help| is_wanted(help, &wanted)).collect();
        // The names tell more than the comments.
        found.sort_by_key(|help| !help.name.to_lowercase().contains(&wanted));
        let count = found.len().min(TOLD_FUNCTIONS);
        ScrollArea::vertical()
            .auto_shrink(false)
            .id_salt("functions")
            .show(ui, |ui| {
                for group in found[..count]
                    .chunk_by(|one, other| one.name == other.name && one.owner() == other.owner())
                {
                    let functions: Vec<_> = group.iter().map(|help| (*help).clone()).collect();
                    let functions = functions.as_slice();
                    HelpText { texts, functions }.show(ui);
                    ui.separator();
                }
            });
    }
}

/// Whether a function is one of those that are looked for.
fn is_wanted(help: &FunctionHelp, wanted: &str) -> bool {
    let told = [&help.name, &help.comment, &help.owner().to_owned()];
    told.into_iter().any(|text| text.to_lowercase().contains(wanted))
}
