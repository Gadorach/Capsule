use serde::{Deserialize, Serialize};

/// How a screen can be opened alone, by somebody who wants to look at it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScreenPreview {
    /// What it is given.
    #[serde(skip_serializing_if = "toml::Table::is_empty")]
    pub arguments: toml::Table,
    /// Whether it only makes sense during a game, over a battle or after one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub needs_game: bool,
    /// Whether it is something the editors use, which is no screen of the game.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub is_tool: bool,
}

impl ScreenPreview {
    /// Whether nothing is told.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
