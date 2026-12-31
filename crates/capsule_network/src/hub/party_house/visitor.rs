use std::time::Duration;

use crate::account::PlayerName;
use crate::hub::Allowance;

/// A player whose computer is there.
#[derive(Debug)]
pub struct Visitor {
    /// The name of the account.
    pub name: PlayerName,
    /// The number of the party of the player, once they have one.
    pub party: Option<u64>,
    /// How much the player can still say.
    pub talk: Allowance,
    /// How often the player can still be told which parties everybody may come into.
    pub search: Allowance,
    /// How long a message takes to go to the player and back.
    pub round_trip: Duration,
}

impl Visitor {
    /// A player who has just come.
    pub fn new(name: PlayerName) -> Self {
        Self {
            name,
            party: None,
            talk: Allowance::default(),
            search: Allowance::default(),
            round_trip: Duration::ZERO,
        }
    }
}
