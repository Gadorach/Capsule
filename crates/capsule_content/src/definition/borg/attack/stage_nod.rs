use serde::{Deserialize, Serialize};

/// How the joint of the waist goes up or down during a stage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageNod {
    /// Angle it goes to, in degrees, above the horizon when it is positive.
    pub to: f32,
    /// Largest turn in a tick, in degrees.
    pub step: f32,
}
