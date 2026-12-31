use serde::{Deserialize, Serialize};

/// A shadow of a borg.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BorgShadow {
    /// Joint it is under.
    pub joint: usize,
    /// Its shape, by its name in the rules.
    pub shape: String,
    /// What its size is multiplied by.
    pub size: f32,
}
