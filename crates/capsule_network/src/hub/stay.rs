use super::hosted_party::HostedParty;
use crate::account::PublicKey;
use crate::party::PartyState;

/// Where the party of a player is kept.
#[derive(Debug)]
pub enum Stay {
    /// On this computer.
    Own(Box<HostedParty>),
    /// On the server, or on the computer of another player.
    With {
        /// What this computer is known by.
        host: PublicKey,
        /// What it tells of the party.
        party: PartyState,
    },
}
