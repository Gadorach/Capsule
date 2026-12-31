use serde::{Deserialize, Serialize};

/// Moving on the ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// Speed.
    pub speed: f32,
    /// Share of the angle to the wanted direction covered each tick.
    pub turn_rate: f32,
    /// Whether the borg keeps its speed for a while when it stops or lands.
    pub slides: bool,
    /// Whether the borg can leave again before it has stopped.
    pub restarts_at_once: bool,
    /// Whether the borg sets off on the other foot each time.
    #[serde(default)]
    pub changes_foot: bool,
    /// Whether the way the borg stops depends on the foot that is on the ground.
    #[serde(default)]
    pub stops_on_either_foot: bool,
}
