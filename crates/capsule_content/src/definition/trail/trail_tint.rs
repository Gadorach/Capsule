use serde::{Deserialize, Serialize};

use super::TrailBlend;

/// How the trails of the borgs of a colour look.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailTint {
    /// Red, green, blue and alpha, from 0 to 1.
    pub colour: [f32; 4],
    /// How they are mixed with what is behind them.
    pub blend: TrailBlend,
}
