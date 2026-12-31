use serde::{Deserialize, Serialize};

use super::PathSubject;

/// How a camera stays in front of something, which may grow.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FrontView {
    /// What it shows.
    pub subject: PathSubject,
    /// Height it looks at, in heights the end of a battle is shown with.
    pub height: f32,
    /// Lowest height it looks at.
    pub least_height: f32,
    /// Height it stays at, unless it looks higher when it starts.
    pub eye_height: f32,
    /// Distance from something without any size, in last distances of the end of a battle.
    pub first_distance: f32,
    /// What the usual size adds to the distance, in the same distances.
    pub distance: f32,
    /// Shortest distance.
    pub least_distance: f32,
}
