use serde::{Deserialize, Serialize};

/// How the lights of a battle change for a while.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightFade {
    /// Ticks they take to change.
    pub change_ticks: u32,
    /// Ticks they stay changed.
    pub hold_ticks: u32,
    /// Ticks they take to come back to what they were.
    pub return_ticks: u32,
    /// Colour of each light then, in the order of the lights of the stage.
    pub colours: Vec<[f32; 3]>,
}
