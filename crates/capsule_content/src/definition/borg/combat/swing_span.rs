use serde::{Deserialize, Serialize};

/// The time a volume of a swing is there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SwingSpan {
    /// Frame of the clip it appears at, or ticks a projectile waits for.
    #[serde(default)]
    pub starts_at: u32,
    /// Last frame of the clip it is there at, or ticks a projectile has it for, or nothing to stay until the swing stops.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_at: Option<u32>,
    /// Whether a volume that has no last frame leaves as soon as the unit plays another sequence.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub leaves_with_sequence: bool,
}
