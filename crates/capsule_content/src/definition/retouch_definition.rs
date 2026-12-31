use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, ListPosition};
use crate::asset::AssetReference;
use crate::definition::common::left_out::{is_unset, is_whole, is_wholly_whole};

/// Pieces of a file that a screen shows otherwise than its script tells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RetouchDefinition {
    /// The file.
    pub scene: AssetReference,
    /// The screen, or nothing for all those that show the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<DefinitionId>,
    /// What changes, by the position of the piece in the file.
    pub pieces: BTreeMap<ListPosition, PieceRetouch>,
}

/// What changes in the way a piece is shown.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PieceRetouch {
    /// What is added to its place.
    pub shift: [f32; 3],
    /// What its size is multiplied by.
    pub size: f32,
    /// What its size is multiplied by along each of its own axes, besides the rest.
    #[serde(skip_serializing_if = "is_wholly_whole")]
    pub stretch: [f32; 3],
    /// How far it turns around the axes of its layer, in degrees.
    #[serde(skip_serializing_if = "is_unset")]
    pub turn: [f32; 3],
    /// What its colours are multiplied by.
    #[serde(skip_serializing_if = "is_wholly_whole")]
    pub colour: [f32; 3],
    /// What its opacity is multiplied by.
    #[serde(skip_serializing_if = "is_whole")]
    pub opacity: f32,
    /// Whether it is never drawn.
    pub is_hidden: bool,
}

impl PieceRetouch {
    /// Nothing changes.
    pub const NONE: Self = Self {
        shift: [0.0; 3],
        size: 1.0,
        stretch: [1.0; 3],
        turn: [0.0; 3],
        colour: [1.0; 3],
        opacity: 1.0,
        is_hidden: false,
    };
}

impl Default for PieceRetouch {
    fn default() -> Self {
        Self::NONE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layer::typed_text;

    #[test]
    fn a_retouch_only_tells_what_changes() {
        let text = "scene = { file = 'title.arc' }\npieces = { 3 = { shift = [1, 2, 0] }, 4 = { is_hidden = true } }";
        let retouch: RetouchDefinition = typed_text(text).expect("a valid definition");
        assert_eq!(retouch.screen, None);
        let moved = PieceRetouch {
            shift: [1.0, 2.0, 0.0],
            ..PieceRetouch::NONE
        };
        let hidden = PieceRetouch {
            is_hidden: true,
            ..PieceRetouch::NONE
        };
        let expected = [(ListPosition(3), moved), (ListPosition(4), hidden)];
        assert_eq!(retouch.pieces, expected.into());
    }

    #[test]
    fn what_does_not_change_in_the_look_is_not_written() {
        let moved = PieceRetouch {
            shift: [1.0, 2.0, 0.0],
            ..PieceRetouch::NONE
        };
        let written = toml::to_string(&moved).expect("a text");
        assert_eq!(
            written,
            "shift = [1.0, 2.0, 0.0]\nsize = 1.0\nis_hidden = false\n"
        );
        let turned = PieceRetouch {
            turn: [0.0, 0.0, 90.0],
            stretch: [2.0, 1.0, 1.0],
            colour: [1.0, 0.5, 0.5],
            opacity: 0.5,
            ..moved
        };
        let written = toml::to_string(&turned).expect("a text");
        assert_eq!(toml::from_str(&written), Ok(turned));
    }
}
