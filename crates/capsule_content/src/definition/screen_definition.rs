use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::common::{DefinitionId, LocalisedText};
use super::contents::{FollowedContents, ScreenContents, ScreenPreview};
use crate::asset::AssetReference;

/// A screen of the game: what it shows, and the script that makes it live.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenDefinition {
    /// What the player calls it.
    #[serde(default)]
    pub name: LocalisedText,
    /// Files that hold the pieces of the screen, by the name the script gives them.
    #[serde(default)]
    pub scenes: BTreeMap<String, AssetReference>,
    /// Files that hold the texts of the screen, by the name the script gives them.
    #[serde(default)]
    pub texts: BTreeMap<String, AssetReference>,
    /// Colours of its letters.
    #[serde(default)]
    pub palette: Option<DefinitionId>,
    /// Functions it shares with other screens.
    #[serde(default)]
    pub uses: Vec<DefinitionId>,
    /// Values the script reads.
    #[serde(default)]
    pub values: toml::Table,
    /// What it shows and does besides its script.
    #[serde(default)]
    pub contents: ScreenContents,
    /// The parts of its contents that its script makes something of.
    #[serde(default)]
    pub follows: BTreeSet<FollowedContents>,
    /// How it can be opened alone.
    #[serde(default)]
    pub preview: ScreenPreview,
    /// Whether what the player chooses goes with the shape of the picture, which is then the original one when other computers play the same game.
    #[serde(default)]
    pub chooses_by_shape: bool,
    /// The script, stored next to the definition.
    pub script: String,
}
