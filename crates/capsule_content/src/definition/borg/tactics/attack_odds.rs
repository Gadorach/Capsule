use serde::{Deserialize, Serialize};

/// Chances that an attack is chosen among those that are possible at the same moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AttackOdds {
    /// On the ground.
    pub still: u32,
    /// During a run for a shot, during a quick step for a strike.
    pub moving: u32,
    /// In the air.
    pub in_air: u32,
}
