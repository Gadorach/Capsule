use std::time::Duration;

use crate::account::PlayerName;

/// Somebody who is about to come into a party, and whom those who keep it do not have to know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Awaited {
    /// The name.
    pub name: PlayerName,
    /// Whether it is already known that they have the same game.
    pub has_same_game: bool,
    /// When they are not awaited any more.
    pub until: Duration,
}
