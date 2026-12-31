use std::collections::BTreeMap;

use capsule_network::account::{PlayerName, PublicKey};
use capsule_network::service::ContestNumber;

use super::session::Session;
use crate::contest::RunningContest;
use crate::store::StoredAccount;
use crate::tournament::KnownPlayers;

/// What the tournaments see of the players.
#[derive(Debug, Clone, Copy)]
pub struct GuestList<'a> {
    /// Everybody.
    pub accounts: &'a BTreeMap<PublicKey, StoredAccount>,
    /// Those who are there.
    pub sessions: &'a BTreeMap<PublicKey, Session>,
    /// The contests that are not over.
    pub contests: &'a BTreeMap<ContestNumber, RunningContest>,
}

impl KnownPlayers for GuestList<'_> {
    fn is_there(&self, player: &PublicKey) -> bool {
        self.sessions.contains_key(player)
    }

    fn is_free(&self, player: &PublicKey) -> bool {
        self.contests
            .values()
            .all(|contest| contest.rank(player).is_none())
    }

    fn points(&self, player: &PublicKey) -> i32 {
        self.accounts.get(player).map_or(0, |account| account.points)
    }

    fn name(&self, player: &PublicKey) -> Option<PlayerName> {
        self.accounts.get(player).map(|account| account.name.clone())
    }
}
