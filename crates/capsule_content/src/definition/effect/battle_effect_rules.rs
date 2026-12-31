use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// What is seen of what happens in a battle.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BattleEffectRules {
    /// Sparks the strikes make, by the line each strike gives.
    pub sparks: Vec<DefinitionId>,
    /// Ticks before another spark appears on the same thing.
    pub spark_ticks: u32,
    /// Flashes that appear where the shots leave, by the line each shot gives.
    pub muzzles: Vec<DefinitionId>,
    /// What appears where a shot meets the floor, a wall or the ceiling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall: Option<DefinitionId>,
    /// What the shots that mark the walls leave there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wall_mark: Option<DefinitionId>,
    /// What appears on something that is struck and guards what is behind it, unless its borg has its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard: Option<DefinitionId>,
    /// What appears on a unit that withstands what a hit gives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withstood: Option<DefinitionId>,
    /// What appears when a unit steps heavily.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tread: Option<DefinitionId>,
    /// What appears when a unit explodes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explosion: Option<DefinitionId>,
    /// What appears where something that stands on the stage breaks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_obstacle: Option<DefinitionId>,
}

impl BattleEffectRules {
    /// Every effect they refer to.
    pub fn all(&self) -> impl Iterator<Item = &DefinitionId> {
        let alone = [
            &self.wall,
            &self.wall_mark,
            &self.guard,
            &self.withstood,
            &self.tread,
            &self.explosion,
            &self.broken_obstacle,
        ];
        let lists = self.sparks.iter().chain(&self.muzzles);
        lists.chain(alone.into_iter().flatten())
    }
}
