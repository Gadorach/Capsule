use serde::{Deserialize, Serialize};

use super::PathSubject;

/// How a camera turns around something.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AroundView {
    /// What it shows.
    pub subject: PathSubject,
    /// What is added to the height the borg is usually looked at.
    #[serde(default)]
    pub height: f32,
    /// Distance, in farthest distances of the borg.
    pub distance: f32,
    /// Angle from the front of what it shows to its first place, in degrees.
    pub turn: f32,
    /// What each tick adds to that angle, in degrees.
    #[serde(default)]
    pub turn_speed: f32,
}
