use serde::{Deserialize, Serialize};

/// How far down the thrust of a stage goes, whatever the unit aims at.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDive {
    /// Least angle under the horizon, in degrees.
    pub least: f32,
    /// Angle under the horizon without any target, in degrees.
    pub blind: f32,
}
