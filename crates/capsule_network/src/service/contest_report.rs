use serde::{Deserialize, Serialize};

/// How a contest ends, as one of the two computers sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContestReport {
    /// The battle is over, and its player has won.
    Won,
    /// The battle is over, and the other player has won.
    Lost,
    /// The battle is over, and nobody has won.
    Drawn,
    /// The other player is not there any more.
    Alone,
    /// The player has left before the end.
    GivenUp,
    /// The two computers do not have the same battle.
    Broken,
}
