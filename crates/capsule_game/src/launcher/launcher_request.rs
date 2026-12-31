use std::collections::BTreeMap;
use std::path::PathBuf;

use capsule_content::definition::common::DefinitionId;

/// What the player asks before the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherRequest {
    /// Play.
    Play,
    /// Choose the image of a disc.
    ChooseDisc,
    /// Try the same disc again.
    Retry,
    /// Turn mods on or off.
    ChangeMods(BTreeMap<DefinitionId, bool>),
    /// Make the game louder by some steps, or quieter.
    TurnVolume(i8),
    /// Start the program again, which is another one now.
    Restart(PathBuf),
    /// Leave the game.
    Quit,
}
