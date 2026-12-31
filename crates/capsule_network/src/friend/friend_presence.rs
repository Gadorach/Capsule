use serde::{Deserialize, Serialize};

use crate::fingerprint::Label;

/// What a friend who is online does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendPresence {
    /// The name the content gives to it.
    pub activity: Label,
    /// How many players are in the party of the friend, who is one of them.
    pub party: usize,
    /// Whether this party is the one of the player.
    pub is_together: bool,
}
