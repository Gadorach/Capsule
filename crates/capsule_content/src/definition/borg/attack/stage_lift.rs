use serde::{Deserialize, Serialize};

/// A change of the vertical speed of a unit when a stage starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageLift {
    /// Vertical speed above which it applies, or nothing for all of them.
    #[serde(default)]
    pub above: Option<f32>,
    /// Ammunition that must be left.
    #[serde(default)]
    pub has: Option<String>,
    /// Share of the vertical speed the unit had that it keeps.
    #[serde(default)]
    pub share: f32,
    /// Vertical speed it wins.
    pub adds: f32,
    /// Change of the vertical speed at each tick from then on, or nothing to keep the one of the unit.
    #[serde(default)]
    pub gravity: Option<f32>,
}
