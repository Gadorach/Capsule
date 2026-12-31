use serde::{Deserialize, Serialize};

/// A point of the body where something can show.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BodyPoint {
    /// Joint it stays on.
    pub joint: usize,
    /// Where it is from this joint, along its axes.
    #[serde(default)]
    pub offset: [f32; 3],
    /// What the size of what shows there is multiplied by.
    pub size: f32,
}
