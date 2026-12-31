use serde::{Deserialize, Serialize};

/// How the groups of obstacles of a stage take turns, so that only some of them are there at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObstacleTurns {
    /// Groups that are there at the same time.
    pub groups: usize,
    /// Ticks after which the group that has been there the longest goes, and another one comes.
    pub ticks: u32,
}
