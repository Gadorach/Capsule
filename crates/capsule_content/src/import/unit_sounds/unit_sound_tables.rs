use capsule_disc::executable::Address;
use serde::Deserialize;

/// Where a version of the game keeps what the units are heard doing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitSoundTables {
    /// Kind of the step of each borg, by family.
    pub treads: Address,
    /// Sound of each kind of step.
    pub tread_sounds: Address,
    /// Sound of a fall, by family.
    pub falls: Address,
    /// First sound of each kind of hit.
    pub hits: Address,
    /// Sounds that last as long as a unit holds them.
    pub held: Address,
}
