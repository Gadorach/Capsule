use serde::{Deserialize, Serialize};

/// What a player has done in the contests of a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Standing {
    /// Place in the ranking, the first one being 1, or nothing before the first contest.
    pub rank: Option<u32>,
    /// What the place comes from.
    pub points: i32,
    /// Contests that the player has won.
    pub wins: u32,
    /// Contests that the player has lost.
    pub losses: u32,
    /// Contests that nobody has won.
    pub draws: u32,
}
