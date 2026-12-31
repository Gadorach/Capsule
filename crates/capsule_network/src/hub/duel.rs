use std::time::Duration;

use crate::account::PublicKey;
use crate::service::Contest;

/// A battle that the server has given to the player, as long as it is not over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Duel {
    /// What the server tells of it.
    pub contest: Contest,
    /// When the player does not wait for the other one any more.
    pub until: Duration,
    /// When what the battle still needs is asked again, which is to be let in or to start.
    pub asks_at: Duration,
    /// Whether the battle has started.
    pub has_started: bool,
    /// Whether the server has told how it ends.
    pub is_over: bool,
}

impl Duel {
    /// Whoever the player meets.
    pub const fn opponent(&self) -> PublicKey {
        self.contest.opponent.key
    }
}
