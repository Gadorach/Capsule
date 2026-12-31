use super::document::ScriptFiles;
use crate::activity::GameSession;
use crate::editor::{EditedMod, EditorFolders};
use crate::interface::InterfaceTexts;

/// What the editor needs from the game.
#[derive(Debug)]
pub struct ScriptEditorView<'a> {
    /// The game, in which the scripts are tried.
    pub session: &'a mut GameSession,
    /// The texts.
    pub texts: &'a InterfaceTexts,
    /// Where the scripts of the game are.
    pub folders: &'a EditorFolders,
    /// The mod that receives the scripts.
    pub receiver: &'a EditedMod,
}

impl ScriptEditorView<'_> {
    /// Where the scripts are read and written.
    pub fn files(&self) -> ScriptFiles<'_> {
        ScriptFiles {
            folders: self.folders,
            library: self.session.library(),
            receiver: self.receiver,
        }
    }
}
