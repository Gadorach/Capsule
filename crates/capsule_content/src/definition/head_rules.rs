use serde::{Deserialize, Serialize};

/// How the heads turn to the targets.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadRules {
    /// Share of the way that is left covered in a tick, from 0 to 1.
    pub share: f32,
    /// Share of its turn a head keeps at each tick when it looks at nothing.
    pub kept: f32,
    /// Farthest target looked at, in degrees to a side of the way the unit faces.
    pub farthest: f32,
}
