use serde::{Deserialize, Serialize};

/// How a unit loses more of the movement it had before the attack near its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlideSlowing {
    /// Distance to the target in space under which it does.
    pub within: f32,
    /// Share it keeps then from a tick to the next one, on top of the usual one.
    pub share: f32,
}
