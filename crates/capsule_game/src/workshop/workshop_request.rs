use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;

use crate::activity::ContentTrial;
use crate::editor::NextScreen;
use crate::program::FileQuestion;

/// What the editors need from the game.
#[derive(Debug)]
pub enum WorkshopRequest {
    /// Let the player choose a file or a folder.
    Choose(FileQuestion),
    /// Play for a while with what is not written.
    Try(ContentTrial),
    /// Go to another screen that the game knows, the editors staying there.
    Show(NextScreen),
    /// Read the content of the game again, some mods being on, the editors staying there.
    Reload(BTreeSet<DefinitionId>),
    /// Go back to the game, which reads its content again when mods are given, these being on.
    Close(BTreeSet<DefinitionId>),
    /// Leave the program.
    Quit,
}
