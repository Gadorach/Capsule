use serde::{Deserialize, Serialize};

use super::HeadSweep;

/// How the head of a borg turns to its target.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeadLook {
    /// Joint whose directions the turns are measured from.
    pub holder: usize,
    /// Turns to the left.
    pub yaw: HeadSweep,
    /// Tilts downwards.
    pub pitch: HeadSweep,
}
