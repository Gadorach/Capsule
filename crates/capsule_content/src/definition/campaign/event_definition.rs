use serde::{Deserialize, Serialize};

use super::{Condition, StoryStep};

/// A scene of the campaign that needs no battle.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct EventDefinition {
    /// When the scene can be seen: all the conditions of one of the lists.
    #[serde(default)]
    pub unlock: Vec<Vec<Condition>>,
    /// The scene.
    #[serde(default)]
    pub steps: Vec<StoryStep>,
    /// Free values the scripts can read.
    #[serde(flatten)]
    pub values: toml::Table,
}
