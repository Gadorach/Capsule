use serde::{Deserialize, Serialize};

/// How a projectile follows its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HomingDefinition {
    /// Ticks before the first change of direction.
    #[serde(default)]
    pub delay: u32,
    /// Ticks between two changes of direction.
    pub period: u32,
    /// Largest change of direction, in degrees.
    pub turn: f32,
    /// Distance to the target under which the projectile goes straight on, for good.
    pub release_distance: f32,
    /// Whether it still follows a target that is behind it.
    #[serde(default = "usual_turns_back")]
    pub turns_back: bool,
    /// Whether it only follows a target it was aimed at.
    #[serde(default)]
    pub needs_aim: bool,
    /// Whether the distance to the target stops at its surface instead of its centre.
    #[serde(default)]
    pub releases_at_surface: bool,
}

const fn usual_turns_back() -> bool {
    true
}
