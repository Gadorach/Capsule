use capsule_network::account::PublicKey;
use capsule_network::service::{ContestKind, ContestOutcome};
use serde::{Deserialize, Serialize};

/// A contest that is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredContest {
    /// What it was for.
    pub kind: ContestKind,
    /// The two players.
    pub players: [PublicKey; 2],
    /// How it ended for the first one.
    pub outcome: ContestOutcome,
    /// Points that the first one has won, the other one having lost as many.
    pub change: i32,
    /// Seconds since 1970 when it ended.
    pub ended_at: u64,
}
