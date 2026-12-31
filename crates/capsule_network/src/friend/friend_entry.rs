use serde::{Deserialize, Serialize};

use super::FriendTie;
use crate::account::{PlayerName, PublicKey, Vow};

/// Another player whom the computer of the player remembers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FriendEntry {
    /// The name.
    pub name: PlayerName,
    /// What the computers know them by.
    pub key: PublicKey,
    /// What they are for the player.
    pub tie: FriendTie,
    /// What they have given to be the friend of the player.
    pub vow: Option<Vow>,
}
