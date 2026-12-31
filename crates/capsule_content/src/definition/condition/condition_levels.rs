use serde::{Deserialize, Serialize};

use super::SizeLevel;

/// What each level of some conditions changes, for the scripts of the rules.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionLevels {
    /// What the tempo of a slowed unit is multiplied by, from the first level.
    #[serde(default)]
    pub slow: Vec<f32>,
    /// What the tempo of a hastened unit is multiplied by, from the first level.
    #[serde(default)]
    pub fast: Vec<f32>,
    /// The scales of sizes, each one from its smallest size.
    #[serde(default)]
    pub sizes: Vec<Vec<SizeLevel>>,
    /// Place of the size every unit starts at in the scales.
    #[serde(default)]
    pub usual_size: usize,
}
