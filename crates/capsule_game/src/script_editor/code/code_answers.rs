use capsule_script::completion::{CallHelp, Completer};
use capsule_script::help::FunctionHelp;
use egui::Id;

use crate::script_editor::document::ScriptDocument;

/// Where something is asked about a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct AskedPlace {
    document: Id,
    revision: u64,
    /// Position in the text, or among its words.
    position: usize,
}

/// What is told about a word.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct WordHelp {
    /// The functions it names.
    pub(super) functions: Vec<FunctionHelp>,
    /// What it holds, as the content of the game tells.
    pub(super) value: Option<String>,
}

/// What is told about the text where the player is, asked again when either changes.
#[derive(Debug, Clone, Default)]
pub(super) struct CodeAnswers {
    call: Option<(AskedPlace, Option<CallHelp>)>,
    word: Option<(AskedPlace, WordHelp)>,
}

impl CodeAnswers {
    /// The function that is being given something where the player writes.
    pub(super) fn call(&mut self, document: &ScriptDocument, completer: &Completer) -> Option<&CallHelp> {
        let place = AskedPlace {
            document: document.id,
            revision: document.revision,
            position: document.selection.cursor,
        };
        if self.call.as_ref().is_none_or(|(asked, _)| *asked != place) {
            self.call = Some((place, completer.call_at(place.position)));
        }
        self.call.as_ref()?.1.as_ref()
    }

    /// What to know about a word, or nothing when nothing is known.
    pub(super) fn word(
        &mut self,
        document: &ScriptDocument,
        completer: &Completer,
        index: usize,
    ) -> Option<&WordHelp> {
        let place = AskedPlace {
            document: document.id,
            revision: document.revision,
            position: index,
        };
        if self.word.as_ref().is_none_or(|(asked, _)| *asked != place) {
            let help = WordHelp {
                functions: completer.functions_at(index),
                value: completer.value_at(index),
            };
            self.word = Some((place, help));
        }
        let (_, help) = self.word.as_ref()?;
        (*help != WordHelp::default()).then_some(help)
    }
}
