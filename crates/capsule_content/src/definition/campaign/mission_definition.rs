use serde::{Deserialize, Serialize};

use super::{Condition, StoryStep};
use crate::definition::battle::BattlePlan;

/// A battle of the campaign, with what makes it possible and what surrounds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionDefinition {
    /// When the mission becomes possible: all the conditions of one of the lists.
    #[serde(default)]
    pub unlock: Vec<Vec<Condition>>,
    /// When the mission goes away: one condition is enough.
    #[serde(default)]
    pub unlist: Vec<Vec<Condition>>,
    /// The scene before the battle.
    #[serde(default)]
    pub before: Vec<StoryStep>,
    /// The scene after a victory.
    #[serde(default)]
    pub after_win: Vec<StoryStep>,
    /// The scene after a defeat.
    #[serde(default)]
    pub after_loss: Vec<StoryStep>,
    /// What is said at the beginning of the battle.
    #[serde(default)]
    pub dialogue: Vec<StoryStep>,
    /// The battle.
    pub battle: BattlePlan,
    /// Free values the scripts can read.
    #[serde(flatten)]
    pub values: toml::Table,
}
