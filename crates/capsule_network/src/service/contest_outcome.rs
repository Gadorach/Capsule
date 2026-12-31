use serde::{Deserialize, Serialize};

/// How a contest ends for a player, once the server knows what both computers tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContestOutcome {
    /// The player has won.
    Won,
    /// The other player has won.
    Lost,
    /// Nobody has won.
    Drawn,
    /// It does not count.
    Void,
}

impl ContestOutcome {
    /// The outcome for the other player.
    #[must_use]
    pub const fn reversed(self) -> Self {
        match self {
            Self::Won => Self::Lost,
            Self::Lost => Self::Won,
            Self::Drawn => Self::Drawn,
            Self::Void => Self::Void,
        }
    }
}
