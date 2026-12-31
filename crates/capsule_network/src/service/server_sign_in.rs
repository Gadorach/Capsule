use serde::{Deserialize, Serialize};

use crate::account::PlayerName;
use crate::friend::FriendBook;

/// What a computer tells the server first, the connection itself proving whose key it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerSignIn {
    /// The name of the account.
    pub name: PlayerName,
    /// Whether the player makes the account.
    pub is_new: bool,
    /// Whether the computer has already used the account, which the server takes in even if it has never heard of it.
    pub is_known: bool,
    /// The friends that the computer remembers, for a server that knows none.
    pub friends: Option<FriendBook>,
}
