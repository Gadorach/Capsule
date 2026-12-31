use serde::{Deserialize, Serialize};

/// Ways to show for a moment what a unit does, one of which is drawn.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraShots {
    /// The ways, each of which has the same chance.
    pub shots: Vec<CameraShot>,
}

/// A way to show a unit for a moment.
///
/// The camera turns around the point it looks at, on a side that is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraShot {
    /// What it shows.
    pub frame: ShotFrame,
    /// Ticks it lasts at most, unless what asks for it gives another number.
    pub ticks: u32,
    /// Whether it waits for the unit to touch something, instead of waiting for its target to be near.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_touch: bool,
    /// Whether it goes on when what the unit does is over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outlasts: bool,
    /// Whether the stick of the player follows it, instead of following the usual camera.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steers: bool,
    /// Angle of the camera above what it looks at, in degrees.
    pub pitch: f32,
    /// Angle to the camera at first, in degrees, from the front of the unit or from the way to its target.
    pub start: f32,
    /// What this angle gains each tick, in degrees.
    #[serde(default)]
    pub turn: f32,
    /// Distance at first, in shares of the one that shows the whole of what it looks at.
    pub distance: f32,
    /// What the distance gains each tick, in shares of the first one.
    #[serde(default)]
    pub drift: f32,
}

/// What a camera shows for a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShotFrame {
    /// The unit and its target.
    Both,
    /// The unit.
    Unit,
    /// Its target.
    Target,
}
