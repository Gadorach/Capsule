use serde::{Deserialize, Serialize};

/// How a unit moves during an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    /// Follows the floor.
    #[default]
    Ground,
    /// Moves freely and falls.
    Air,
}
