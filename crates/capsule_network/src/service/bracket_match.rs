use serde::{Deserialize, Serialize};

use crate::account::PlayerName;

/// A match of a tournament.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct BracketMatch {
    /// The two players, a place being empty until its match of the round before is over, or for good when nobody takes it.
    pub players: [Option<PlayerName>; 2],
    /// Which of the two goes on, once it is known.
    pub winner: Option<u8>,
}
