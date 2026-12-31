use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ShowStep;
use super::common::DefinitionId;

/// What the hits of a team gather, and how its units use it together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BurstDefinition {
    /// What a team gathers before it can start its burst.
    pub full: f32,
    /// Ticks the burst lasts.
    pub ticks: u32,
    /// Units that must ask for it together, in a team that has as many.
    pub callers: usize,
    /// What the team shows first, one step after the other.
    #[serde(default)]
    pub show: Vec<ShowStep>,
    /// What the hits of the team of a commander gather is multiplied by.
    #[serde(default)]
    pub commander_gains: BTreeMap<DefinitionId, f32>,
}
