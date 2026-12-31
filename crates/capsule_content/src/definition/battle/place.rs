use serde::{Deserialize, Serialize};

/// Where a unit comes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Place {
    /// A place of the stage, a height of 0 meaning on the ground.
    At([f32; 3]),
    /// A place that depends on the battle.
    Named(NamedPlace),
}

/// A place that depends on the battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedPlace {
    /// Near a unit of the same team.
    NearAlly,
}

impl Default for Place {
    fn default() -> Self {
        Self::Named(NamedPlace::NearAlly)
    }
}
