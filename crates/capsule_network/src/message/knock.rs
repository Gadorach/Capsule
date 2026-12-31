use serde::{Deserialize, Serialize};

use crate::fingerprint::Fingerprint;
use crate::party::{MemberNote, PartyWord};

/// What a player tells the computer that keeps the party they want to go into, or a friend who is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Knock {
    /// What the game of the player is made of.
    pub fingerprint: Fingerprint,
    /// Whether the player waits for the others to play.
    pub is_ready: bool,
    /// What the player shows the others.
    pub note: MemberNote,
    /// The word of the party, for somebody who has been given it.
    pub word: Option<PartyWord>,
}
