use serde::{Deserialize, Serialize};

/// Fastest moves of a borg that pushes itself.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedLimits {
    /// Highest speed it gives itself.
    pub speed: f32,
    /// Highest vertical speed.
    pub rise: f32,
}

impl Default for SpeedLimits {
    /// No limit.
    fn default() -> Self {
        Self {
            speed: f32::MAX,
            rise: f32::MAX,
        }
    }
}
