use serde::{Deserialize, Serialize};

use super::DamageCurves;

/// What changes the damage of a hit, by who leads each side of it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DamageDefinition {
    /// The units of the players.
    pub players: DamageCurves,
    /// The units of the machine.
    pub machine: DamageCurves,
}
