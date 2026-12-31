use serde::{Deserialize, Serialize};

use super::{FriendPresence, FriendTie};
use crate::account::PlayerName;

/// Another player, as the player sees them in their list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendState {
    /// The name.
    pub name: PlayerName,
    /// What they are for the player.
    pub tie: FriendTie,
    /// Whether they wait for the player in their party.
    pub has_invited: bool,
    /// What they do, only told to friends and only while they are online.
    pub presence: Option<FriendPresence>,
}
