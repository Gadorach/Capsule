use serde::{Deserialize, Serialize};

/// When the walls hold a unit between them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WedgeDefinition {
    /// Number of times they push it in a tick at least.
    pub pushes: u32,
    /// Least share of all that pushes it that goes straight up.
    pub lift: f32,
}
