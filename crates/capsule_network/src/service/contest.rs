use serde::{Deserialize, Serialize};

use super::{ContestKind, ContestNumber, ContestRules};
use crate::account::{PlayerName, PublicKey};

/// A battle between two players whose end counts for the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contest {
    /// What tells it from the others.
    pub number: ContestNumber,
    /// What it is for.
    pub kind: ContestKind,
    /// What it is played with.
    pub rules: ContestRules,
    /// Whoever the player meets.
    pub opponent: ContestPlayer,
    /// Whether the player is the first one of the party of both, into which the other one comes.
    pub is_host: bool,
    /// Seconds both players have to meet, after which the one who is not there loses.
    pub patience: u32,
}

/// Somebody who plays a contest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContestPlayer {
    /// The name of the account.
    pub name: PlayerName,
    /// What the computers know the player by.
    pub key: PublicKey,
    /// What the player has in the ranking.
    pub points: i32,
}
