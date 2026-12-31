use serde::Deserialize;

use crate::definition::audio::SoundName;

/// What the disc keeps in no table about the thrown weapons.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThrownBindings {
    /// Ticks before a weapon disappears.
    pub lifetime: u32,
    /// How a weapon turns in each tick around its own axes, in degrees.
    pub spin: [f32; 3],
    /// Trails it leaves, by their records.
    pub trails: Vec<u32>,
    /// The records that leave the double of the unit.
    pub of_double: Vec<u32>,
    /// What is heard when a weapon leaves.
    pub sound: SoundName,
}
