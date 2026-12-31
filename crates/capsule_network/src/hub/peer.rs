use std::time::Duration;

use super::allowance::Allowance;
use crate::account::{PlayerName, Vow};
use crate::message::{Knock, Presence};

/// Another computer that this one talks to.
#[derive(Debug)]
pub struct Peer {
    /// The name its player gives.
    pub name: PlayerName,
    /// Since when it is there.
    pub came_at: Duration,
    /// What its player does, once they have told it to their friend.
    pub presence: Option<Presence>,
    /// What its player gives to be a friend, as long as their name is not checked.
    pub request: Option<Vow>,
    /// What its player says to go into the party, as long as their name is not checked.
    pub knock: Option<Knock>,
    /// How much it can still say.
    pub talk: Allowance,
    /// How long a message takes to come to it and back.
    pub round_trip: Duration,
}

impl Peer {
    /// A computer that has just come.
    pub fn new(name: PlayerName, came_at: Duration) -> Self {
        Self {
            name,
            came_at,
            presence: None,
            request: None,
            knock: None,
            talk: Allowance::default(),
            round_trip: Duration::ZERO,
        }
    }
}
