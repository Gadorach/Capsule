use serde::{Deserialize, Serialize};

use super::{MemberNote, MemberState};
use crate::account::{PlayerName, PublicKey};

/// Somebody of a party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyMember {
    /// What the computers know them by.
    pub key: PublicKey,
    /// The name.
    pub name: PlayerName,
    /// What they do.
    pub state: MemberState,
    /// What they show the others.
    pub note: MemberNote,
    /// Milliseconds that a message takes to go to the computer that keeps the party and back, once it is known.
    pub trip: Option<u16>,
}
