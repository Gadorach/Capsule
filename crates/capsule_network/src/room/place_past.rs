use serde::{Deserialize, Serialize};

/// What somebody has done of a game by a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PlacePast {
    /// Ticks that go on without any input before the next one.
    pub quiet: u32,
    /// Inputs that have been played.
    pub given: u32,
}
