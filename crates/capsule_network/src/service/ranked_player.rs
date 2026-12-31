use serde::{Deserialize, Serialize};

use super::Standing;
use crate::account::PlayerName;

/// A line of the ranking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RankedPlayer {
    /// The name of the account.
    pub name: PlayerName,
    /// What the player has done.
    pub standing: Standing,
}
