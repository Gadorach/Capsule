use serde::{Deserialize, Serialize};

/// Number of directions a turn is sorted in, from straight ahead to the opposite way.
const TURN_DIRECTIONS: usize = 5;

/// First steps, while the borg turns to its direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walk {
    /// Speeds from a turn straight ahead to a turn the opposite way.
    pub speeds: [f32; TURN_DIRECTIONS],
    /// Length of the turn, from straight ahead to the opposite way.
    pub turn_ticks: [u32; TURN_DIRECTIONS],
}
