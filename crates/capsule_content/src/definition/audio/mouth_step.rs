use serde::{Deserialize, Serialize};

/// A change of the mouth of someone who speaks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MouthStep {
    /// Seconds since the start of the clip.
    pub time: f64,
    /// Number of the drawing of the mouth, 0 being closed.
    pub picture: u32,
}
