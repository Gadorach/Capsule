use std::time::Duration;

use serde::{Deserialize, Serialize};

/// How many times longer than its own time a battle can last, on computers that cannot keep up.
const SLOWNESS: u32 = 2;

/// Seconds that everybody waits for somebody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Patience {
    /// For both players of a ranked battle to be there.
    pub meeting: u32,
    /// For both players of a match of a tournament to be there.
    pub tournament: u32,
    /// For the second player to tell how a battle ends once the first one has.
    pub report: u32,
    /// For the end of a battle that has no time.
    pub battle: u32,
    /// During which a tournament that is over is still shown.
    pub glory: u32,
}

impl Patience {
    /// Longest time a battle lasts whose rules give it some seconds, the scenes around it included.
    #[must_use]
    pub fn battle(&self, seconds: u32) -> Duration {
        let longest = if seconds == 0 {
            self.battle
        } else {
            seconds.saturating_mul(SLOWNESS).saturating_add(self.battle)
        };
        Duration::from_secs(longest.into())
    }
}
