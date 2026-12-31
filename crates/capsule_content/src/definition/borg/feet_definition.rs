use serde::{Deserialize, Serialize};

use super::LegDefinition;

/// The feet a borg stands on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeetDefinition {
    /// The legs that end with them.
    pub legs: Vec<LegDefinition>,
    /// Joint of its hips.
    pub hip_joint: usize,
    /// Whether it comes down on them, instead of on its place.
    ///
    /// In the air they are higher than its place, which they pull up as it lands.
    pub lands: bool,
}
