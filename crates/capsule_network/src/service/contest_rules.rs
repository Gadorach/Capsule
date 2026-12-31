use serde::{Deserialize, Serialize};

/// What the battle of a contest is played with, the same for both players.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContestRules {
    /// The energy of each side, which pays for the borgs of its force.
    pub energy: u32,
    /// Seconds the battle lasts, after which nobody wins, or 0 for a battle without any end.
    pub seconds: u32,
    /// The level of every borg, whatever the save of its player tells.
    pub level: u8,
}
