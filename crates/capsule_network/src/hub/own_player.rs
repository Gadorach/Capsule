use crate::account::{AccountKey, PlayerName, PublicKey};
use crate::fingerprint::Fingerprint;
use crate::friend::Occupation;
use crate::party::MemberNote;

/// The player of this computer.
#[derive(Debug, Clone)]
pub struct OwnPlayer {
    /// The name of the account.
    pub name: PlayerName,
    /// What proves that the player is there.
    pub key: AccountKey,
    /// What the others know the player by.
    pub id: PublicKey,
    /// What the game of the computer is made of.
    pub fingerprint: Fingerprint,
    /// What the player does.
    pub occupation: Occupation,
    /// What the player shows the others of their party.
    pub note: MemberNote,
}
