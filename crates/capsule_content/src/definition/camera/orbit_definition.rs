use serde::{Deserialize, Serialize};

/// How the camera moves around a unit once the battle is over.
///
/// The heights are in shares of the height each borg gives for this, and the distances in shares of its own ones.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitDefinition {
    /// Height of the point the camera looks at.
    pub height: f32,
    /// Height of the camera, besides what follows.
    pub rise: f32,
    /// What is added to the height of the camera at first.
    pub lift: f32,
    /// What the addition is multiplied by each tick.
    #[serde(default = "unchanged")]
    pub lift_keep: f32,
    /// What the addition gains each tick, as a distance.
    #[serde(default)]
    pub lift_speed: f32,
    /// Greatest addition.
    pub lift_limit: f32,
    /// Distance the camera ends at, in shares of the one of the borg.
    #[serde(default = "unchanged")]
    pub distance: f32,
    /// Ticks the camera takes to come there, 0 meaning that it stays at the first distance.
    pub distance_ticks: u32,
    /// Whether the camera ends on one of the sides of the borg, and not in front of it.
    #[serde(default)]
    pub ends_on_side: bool,
    /// Angle to the last place of the camera at first, on the other side of the borg, in degrees.
    #[serde(default)]
    pub turn: f32,
    /// What this angle is multiplied by each tick.
    #[serde(default = "unchanged")]
    pub turn_keep: f32,
    /// What this angle gains each tick, in degrees.
    #[serde(default)]
    pub turn_speed: f32,
}

const fn unchanged() -> f32 {
    1.0
}
