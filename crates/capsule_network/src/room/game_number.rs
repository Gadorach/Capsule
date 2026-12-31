use serde::{Deserialize, Serialize};

/// Names a game for the relay, so that what comes late from one is never taken for the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
pub struct GameNumber(u32);

impl GameNumber {
    /// The one of the game after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}
