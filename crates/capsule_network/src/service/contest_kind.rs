use serde::{Deserialize, Serialize};

use super::TournamentName;

/// What two players meet for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContestKind {
    /// Their places in the ranking.
    Ranked,
    /// A match of a tournament.
    Tournament {
        /// The tournament.
        name: TournamentName,
        /// How many players are left in this round, the last one having two of them.
        left: u32,
    },
}
