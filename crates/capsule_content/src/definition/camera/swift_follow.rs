use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// How the camera keeps up with a unit that suddenly goes away, or that stands on another one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwiftFollow {
    /// Share of the way to its place the camera covers each tick, at any distance from the unit.
    pub follow: f32,
    /// Roles of the actions it does so for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<DefinitionId>,
}

impl SwiftFollow {
    /// Whether the camera keeps up with a unit whose action plays a role.
    #[must_use]
    pub fn is_for(&self, role: &str) -> bool {
        self.roles.iter().any(|swift| swift.as_str() == role)
    }
}
