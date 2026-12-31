use serde::{Deserialize, Serialize};

use super::{Knock, Presence, Refusal};
use crate::account::{PublicKey, Vow};

/// What two players tell each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FriendMessage {
    /// The player wants to be the friend of the other one, or agrees to it.
    Befriend(Vow),
    /// The player does not want it, or not any more.
    Unfriend,
    /// What the player does.
    Does(Presence),
    /// The player asks the other one to come into their party.
    Invite,
    /// The player wants to go into the party of the other one.
    Knock(Box<Knock>),
    /// The party is kept by this computer, which lets the other player in.
    Door(PublicKey),
    /// The other one cannot go into the party.
    Shut(Refusal),
}
