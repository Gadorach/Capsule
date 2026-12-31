use std::time::Duration;

use crate::account::PublicKey;
use crate::party::PartyWord;

/// What a player does to go into the party of a friend, or of somebody who has given them its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Errand {
    /// The friend, or the computer that kept the party when its word was given.
    pub friend: PublicKey,
    /// The computer that keeps the party, once the friend has told it.
    pub host: Option<PublicKey>,
    /// The word, if the player has been given one.
    pub word: Option<PartyWord>,
    /// When the player gives up.
    pub until: Duration,
}

impl Errand {
    /// The computer that lets the player in.
    pub fn door(&self) -> PublicKey {
        self.host.unwrap_or(self.friend)
    }
}
