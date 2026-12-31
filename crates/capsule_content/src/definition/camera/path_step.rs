use serde::{Deserialize, Serialize};

use super::PathWay;

/// Something a camera does for some ticks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PathStep {
    /// Ticks it lasts, or nothing when who asks for it chooses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticks: Option<u32>,
    /// What the camera does.
    #[serde(flatten)]
    pub way: PathWay,
}
