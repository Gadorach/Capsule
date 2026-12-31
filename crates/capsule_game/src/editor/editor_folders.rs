use std::path::PathBuf;

use super::DefinitionFolder;

/// Where the editor writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorFolders {
    /// The definitions of the game, which receive what only needs the disc.
    pub game: DefinitionFolder,
    /// The mods the player makes, which receive the files of the player.
    pub mods: PathBuf,
}
