use serde::{Deserialize, Serialize};

/// How a unit goes up or down to the height of its target as it goes ahead.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageClimb {
    /// Share of the height that is left covered in a tick.
    pub share: f32,
    /// Height above the target it goes to.
    #[serde(default)]
    pub above: f32,
    /// Highest speed up or down.
    #[serde(default)]
    pub highest: Option<f32>,
}
