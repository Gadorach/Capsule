use serde::{Deserialize, Serialize};

/// How the units that have feet keep them on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlantingRules {
    /// Share of the way to where the lowest foot wants the hips that they go in a tick.
    pub follow: f32,
    /// Share of their way that is left a tick later once no foot holds the hips.
    pub kept: f32,
    /// How far a leg stretches at most, as a share of its length.
    pub longest: f32,
}
