use serde::{Deserialize, Serialize};

/// The ammunition a part of the body stands for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeededAmmunition {
    /// Name of the ammunition.
    pub ammunition: String,
    /// Shots there must be left.
    pub count: u32,
    /// Size of the part when there are fewer.
    #[serde(default)]
    pub size: f32,
    /// Whether the part the unit has lost also waits for them to come back.
    #[serde(default)]
    pub holds_back: bool,
}
