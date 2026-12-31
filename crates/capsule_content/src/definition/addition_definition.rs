use serde::{Deserialize, Serialize};

use super::common::LocalisedText;

/// Something the game has in itself without letting the player reach it, which can be turned on and off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdditionDefinition {
    /// Displayed name.
    pub name: LocalisedText,
    /// Whether it is on: until the player chooses in the definition, after that choice in the library.
    pub is_on: bool,
}
