use serde::{Deserialize, Serialize};

use super::HeadRules;

/// What becomes of the joints that aim at nothing.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JointRules {
    /// Stances in which they stay where they are.
    #[serde(default)]
    pub held_in: Vec<String>,
    /// Stances that put them back at once.
    #[serde(default)]
    pub reset_in: Vec<String>,
    /// How the heads turn to the targets.
    #[serde(default)]
    pub head: HeadRules,
}
