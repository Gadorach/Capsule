use serde::{Deserialize, Serialize};

/// Where the camera stays while a borg does one of its actions, instead of its usual place.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleView {
    /// Height of the point the camera looks at.
    pub height: f32,
    /// Nearest the camera comes.
    pub minimum_distance: f32,
    /// Farthest the camera stays.
    pub maximum_distance: f32,
}
