use serde::{Deserialize, Serialize};

/// What sums up the state of a game after a tick, which is the same on every computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateDigest {
    /// Ticks played.
    pub tick: u32,
    /// The digest.
    pub digest: u64,
}
