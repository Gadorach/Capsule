use serde::{Deserialize, Serialize};

/// Why the server does not do what a player asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerRefusal {
    /// The player already plays a contest or looks for one.
    AlreadyPlaying,
    /// There is no such tournament.
    UnknownTournament,
    /// The tournament has started.
    ClosedTournament,
    /// Every place of the tournament is taken.
    FullTournament,
    /// The others who enter the tournament do not have the same version of the game.
    OtherGame,
    /// The server closes soon for a while, and nothing that counts starts any more.
    Maintenance,
}
