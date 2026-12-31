use serde::{Deserialize, Serialize};

/// Where a unit looks when it comes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Facing {
    /// An angle in degrees around the Y axis.
    Angle(f32),
    /// Towards something.
    Towards(FacingTarget),
}

/// What a unit can look at when it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacingTarget {
    /// The middle of the stage.
    Centre,
    /// The unit of the player.
    Player,
    /// The ally of the player.
    Ally,
}

impl Default for Facing {
    fn default() -> Self {
        Self::Towards(FacingTarget::Centre)
    }
}
