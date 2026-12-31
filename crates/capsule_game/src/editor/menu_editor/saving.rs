//! What becomes of the changes.

use capsule_content::library::ContentLibrary;
use tracing::info;

use super::MenuEditor;
use crate::editor::{EditWriter, EditedMod, EditorError, EditorFolders};
use crate::interface::InterfaceTexts;

impl MenuEditor {
    /// Writes what has changed, the files of the player going to a mod.
    pub fn save(
        &mut self,
        library: &ContentLibrary,
        folders: &EditorFolders,
        texts: &InterfaceTexts,
        receiver: &EditedMod,
    ) {
        match self.write(library, folders, receiver) {
            Ok(()) => self.message = Some((texts.interface("saved").to_owned(), false)),
            Err(error) => self.tell(Err(error)),
        }
    }

    /// Writes what has changed.
    pub(super) fn write(
        &mut self,
        library: &ContentLibrary,
        folders: &EditorFolders,
        modification: &EditedMod,
    ) -> Result<(), EditorError> {
        let writer = EditWriter {
            library,
            folders,
            modification,
        };
        writer.write(&self.draft, &self.saved)?;
        info!("menus saved");
        self.has_written |= self.draft.needs_mod(&self.saved);
        self.saved = self.draft.clone();
        Ok(())
    }
}
