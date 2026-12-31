use serde::{Deserialize, Serialize};

use super::common::DefinitionId;

/// How a unit appears in a battle.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArrivalDefinition {
    /// Ticks the unit takes to grow.
    pub growth_ticks: u32,
    /// Colour added to it from the first of these ticks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<DefinitionId>,
    /// Share of its size the unit grows to before it becomes a giant, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub giant: Option<GiantGrowth>,
    /// Ticks before someone plays the unit once it has grown.
    pub rest_ticks: u32,
}

impl ArrivalDefinition {
    /// The colours added to the unit while it appears.
    pub fn glows(&self) -> impl Iterator<Item = &DefinitionId> {
        let giant = self.giant.iter().filter_map(|giant| giant.glow.as_ref());
        self.glow.iter().chain(giant.map(|giant| &giant.glow))
    }
}

/// How a unit that has appeared small becomes a giant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GiantGrowth {
    /// Share of its usual size it has before.
    pub first_size: f32,
    /// Ticks it waits.
    pub wait_ticks: u32,
    /// Colour added to it before the end of the wait.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow: Option<GiantGlow>,
    /// Ticks it takes to grow.
    pub growth_ticks: u32,
}

/// What announces that a unit becomes a giant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GiantGlow {
    /// Colour added to it.
    pub glow: DefinitionId,
    /// Ticks left to wait when it starts.
    pub ticks_left: u32,
}
