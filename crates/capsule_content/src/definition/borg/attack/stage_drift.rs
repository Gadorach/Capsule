use serde::{Deserialize, Serialize};

/// How a unit drifts where the stick is held, from the moment it starts to be held.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDrift {
    /// Speed it sets off at.
    pub speed: f32,
    /// Speed it loses in each tick.
    pub loss: f32,
    /// Lowest speed as long as the stick is held.
    pub least: f32,
}
