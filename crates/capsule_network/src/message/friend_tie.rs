use serde::{Deserialize, Serialize};

/// What another player is for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FriendTie {
    /// Both have agreed to be friends.
    Friend,
    /// The player has asked the other one, who has not answered yet.
    Asked,
    /// The other one has asked the player, who has not answered yet.
    Asks,
}
