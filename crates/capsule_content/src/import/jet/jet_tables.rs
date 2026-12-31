use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where a version of the game keeps the jets.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetTables {
    /// Jets a body can carry.
    pub jets: Address,
    /// Function that gives a jet to a unit.
    pub maker: Address,
}
