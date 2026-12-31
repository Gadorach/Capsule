use std::collections::BTreeSet;

use capsule_network::account::{PlayerName, PublicKey};
use capsule_network::friend::FriendBook;
use serde::{Deserialize, Serialize};

/// A player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAccount {
    /// What the computers know the player by, which comes from the name and the password.
    pub key: PublicKey,
    /// The name, as it was first written.
    pub name: PlayerName,
    /// Seconds since 1970 when the account was made.
    pub made_at: u64,
    /// Everybody in the list of the player.
    #[serde(default)]
    pub friends: FriendBook,
    /// What the place in the ranking comes from.
    pub points: i32,
    /// Contests that the player has won.
    #[serde(default)]
    pub wins: u32,
    /// Contests that the player has lost.
    #[serde(default)]
    pub losses: u32,
    /// Contests that nobody has won.
    #[serde(default)]
    pub draws: u32,
    /// The names of what the player has won.
    #[serde(default)]
    pub prizes: BTreeSet<String>,
}

impl StoredAccount {
    /// A new player.
    #[must_use]
    pub const fn new(
        key: PublicKey,
        name: PlayerName,
        friends: FriendBook,
        points: i32,
        made_at: u64,
    ) -> Self {
        Self {
            key,
            name,
            made_at,
            friends,
            points,
            wins: 0,
            losses: 0,
            draws: 0,
            prizes: BTreeSet::new(),
        }
    }

    /// Whether the player has a place in the ranking.
    #[must_use]
    pub const fn has_fought(&self) -> bool {
        self.wins > 0 || self.losses > 0 || self.draws > 0
    }
}
