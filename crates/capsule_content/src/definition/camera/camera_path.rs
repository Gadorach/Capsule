use serde::{Deserialize, Serialize};

use super::{AwaitedUnits, PathStep};

/// How the camera of a player shows something for a while instead of following its unit.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraPath {
    /// The units that wait for its end.
    #[serde(default)]
    pub awaits: AwaitedUnits,
    /// Whether nothing else than what it shows is on the screen, between two dark bars.
    #[serde(default)]
    pub has_bars: bool,
    /// Whether a player can end it.
    #[serde(default)]
    pub can_be_left: bool,
    /// What it does, in order, a step that ends giving way to the next one within the same tick.
    pub steps: Vec<PathStep>,
}
