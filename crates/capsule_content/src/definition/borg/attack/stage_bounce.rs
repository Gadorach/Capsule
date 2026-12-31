use serde::{Deserialize, Serialize};

/// How a unit is thrown away from where it was going, straight up at first, then more and more backwards.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageBounce {
    /// Its speed.
    pub speed: f32,
    /// Height it goes to for each step backwards.
    pub rise: f32,
}
