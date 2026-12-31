use serde::{Deserialize, Serialize};

/// Where a tournament is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TournamentStep {
    /// Players can still enter.
    Open {
        /// Seconds before it starts, or nothing when it starts once it is full.
        starts_in: Option<u32>,
    },
    /// The matches are played.
    Playing,
    /// Somebody has won it, or nobody has come.
    Over,
}
