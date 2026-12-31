use serde::{Deserialize, Serialize};

/// How a unit comes closer and closer to a place above its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageSeek {
    /// Share of the way that is left covered in a tick.
    pub share: f32,
    /// Distance above the target.
    pub above: f32,
    /// Distance straight ahead of the place without any target.
    pub ahead: f32,
}
