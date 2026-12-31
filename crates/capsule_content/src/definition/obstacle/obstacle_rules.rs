use serde::{Deserialize, Serialize};

use super::DebrisRules;

/// What all the obstacles have in common.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstacleRules {
    /// Ticks an obstacle that is hit is lit up.
    pub flash_ticks: u32,
    /// Colour added to its own meanwhile.
    pub flash: [f32; 3],
    /// How what they break into flies away.
    pub debris: DebrisRules,
}
