use serde::{Deserialize, Serialize};

/// One of the sizes a unit can have.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeLevel {
    /// What its usual size is multiplied by.
    pub scale: f32,
    /// What the speed of its clips is multiplied by.
    pub tempo: f32,
    /// What the length of its moves is multiplied by.
    pub stride: f32,
}
