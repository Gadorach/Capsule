use serde::{Deserialize, Serialize};

/// How fast a unit turns to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnSpeed {
    /// As fast as when it strikes.
    #[default]
    Strike,
    /// As fast as when it shoots.
    Aim,
    /// In a tick, however far.
    AtOnce,
}
