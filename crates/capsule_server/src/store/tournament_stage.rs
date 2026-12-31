use serde::{Deserialize, Serialize};

use crate::tournament::Bracket;

/// Where a tournament is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TournamentStage {
    /// Players can enter.
    #[default]
    Open,
    /// The matches are played.
    Playing(Bracket),
    /// It is over.
    Over {
        /// How it went, unless too few players came.
        bracket: Option<Bracket>,
        /// Seconds since 1970 when it ended.
        ended_at: u64,
    },
}
