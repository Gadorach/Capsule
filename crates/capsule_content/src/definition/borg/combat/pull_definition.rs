use serde::{Deserialize, Serialize};

/// How something pulls the projectiles of everybody to it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PullDefinition {
    /// What each tick adds to the speed at which a projectile comes.
    pub gain: f32,
    /// Greatest speed at which it comes.
    pub most: f32,
    /// Distance from there under which it disappears.
    pub reach: f32,
}
