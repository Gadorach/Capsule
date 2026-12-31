use std::fmt;

use crate::definition::common::DefinitionId;

/// Where a file comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetOrigin {
    /// The disc of the player.
    Disc,
    /// The files shipped with the game.
    Game,
    /// The mod that has this name.
    Modification(DefinitionId),
}

impl fmt::Display for AssetOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disc => formatter.write_str("the disc"),
            Self::Game => formatter.write_str("the game"),
            Self::Modification(id) => write!(formatter, "the mod `{id}`"),
        }
    }
}
