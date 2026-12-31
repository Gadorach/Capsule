use serde::{Deserialize, Serialize};

/// How early the units that have feet land: as soon as the floor is under what is the lowest of their body.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandingDefinition {
    /// Share of the height of what is the lowest that counts.
    pub share: f32,
    /// How far under the hips the lowest part is at most, as a share of their height when the unit stands.
    pub hips: f32,
    /// How high the lowest part is at most, as a share of the height of the head.
    pub head: f32,
}
