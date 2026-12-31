use serde::{Deserialize, Serialize};

use super::{ContestKind, ContestNumber, ContestOutcome, Standing};
use crate::account::PlayerName;

/// What a contest changes for a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    /// The contest.
    pub number: ContestNumber,
    /// What it was for.
    pub kind: ContestKind,
    /// Whoever the player has met.
    pub opponent: PlayerName,
    /// How it ends.
    pub outcome: ContestOutcome,
    /// Points that the player has won, or lost when there are less than none.
    pub change: i32,
    /// What the player has from now on.
    pub standing: Standing,
}
