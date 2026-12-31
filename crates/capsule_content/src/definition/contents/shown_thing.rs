use serde::{Deserialize, Serialize};

use super::WrittenRing;
use crate::asset::{AssetReference, PictureReference};
use crate::definition::common::{DefinitionId, LocalisedText};

/// What a piece of the contents of a screen shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ShownThing {
    /// A piece of a file: one of the disc or a model of the player.
    Piece(PictureReference),
    /// A picture of the player, a pixel being as large as a unit and its middle being its place.
    Picture(AssetReference),
    /// Something written.
    Text {
        /// How it is written.
        style: DefinitionId,
        /// What it says.
        words: LocalisedText,
    },
    /// Something written around a ring.
    Ring(WrittenRing),
    /// A borg, as in a battle.
    Borg {
        /// The borg.
        borg: DefinitionId,
        /// Its colour.
        colour: String,
        /// The clip or the sequence it plays.
        movement: String,
        /// The rules of the battles it acts as in.
        rules: DefinitionId,
    },
}
