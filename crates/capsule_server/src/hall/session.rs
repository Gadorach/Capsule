use std::collections::BTreeSet;

use capsule_network::account::PublicKey;
use capsule_network::hub::Allowance;

/// What the server knows of a player who is there.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Session {
    /// How much the player can still ask.
    pub talk: Allowance,
    /// Those who play with the player, and who can have what the player has won.
    pub borrowers: BTreeSet<PublicKey>,
}
