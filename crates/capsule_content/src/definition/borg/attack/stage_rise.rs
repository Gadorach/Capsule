use serde::{Deserialize, Serialize};

/// A hop as high as the unit goes fast, which gives the vertical speed and the gravity.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageRise {
    /// Vertical speed, as a share of the speed the unit sets off with.
    pub share: f32,
    /// Lowest vertical speed.
    pub least: f32,
    /// Ticks the unit takes to stop going up.
    pub ticks: f32,
}
