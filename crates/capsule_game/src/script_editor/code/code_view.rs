use capsule_script::completion::{Completer, Dictionary};
use capsule_script::link::ScriptFamily;

use crate::interface::InterfaceTexts;
use crate::script_editor::document::ScriptDocument;

/// What is known about the script that is written.
#[derive(Debug, Clone, Copy)]
pub struct CodeView<'a> {
    /// The texts of the editor.
    pub texts: &'a InterfaceTexts,
    /// The script and those it goes with.
    pub family: &'a ScriptFamily,
    /// What the game gives it.
    pub dictionary: &'a Dictionary,
}

impl<'a> CodeView<'a> {
    /// What tells what can be written in the script.
    pub fn completer(&self, document: &'a ScriptDocument) -> Completer<'a> {
        Completer {
            script: &document.text,
            words: &document.reading.words,
            family: self.family,
            dictionary: self.dictionary,
        }
    }
}
