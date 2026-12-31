use serde::{Deserialize, Serialize};

use crate::account::{PlayerName, Vow};
use crate::friend::FriendTie;

/// What a computer tells of its player to one it has just reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Greeting {
    /// The name of the account.
    pub name: PlayerName,
    /// What the other player is for this one.
    pub tie: Option<FriendTie>,
    /// What this player gives to be the friend of the other one, unless they do not want to.
    pub vow: Option<Vow>,
    /// What the other player has given before, whose computer may not know it any more.
    pub given: Option<Vow>,
}
