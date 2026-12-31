use serde::{Deserialize, Serialize};

use crate::fingerprint::Label;

/// What a player tells their friends of what they do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    /// The name the content gives to it.
    pub activity: Label,
    /// How many players are in the party of the player, who is one of them.
    pub party: usize,
}
