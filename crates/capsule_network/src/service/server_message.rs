use serde::{Deserialize, Serialize};

use super::{
    Contest, ContestNumber, Prize, RankedPlayer, ServerRefusal, ServerWelcome, Standing, TournamentState,
    Verdict,
};
use crate::account::{PlayerName, PublicKey};
use crate::message::{SignInRefusal, WireMessage};

/// What the server tells a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// The player is there.
    Welcome(Box<ServerWelcome>),
    /// The account cannot be used, or not any more, after which nothing comes.
    TurnedAway(SignInRefusal),
    /// Who has a name.
    Found {
        /// The name.
        name: PlayerName,
        /// The player, if anybody has it.
        key: Option<PublicKey>,
    },
    /// What the player asks is not done.
    Refused(ServerRefusal),
    /// The player looks for somebody, or not any more.
    Seeking(bool),
    /// The player has somebody to meet.
    Meet(Box<Contest>),
    /// How a contest of the player ends.
    Judged(Box<Verdict>),
    /// A contest that the player tells the end of is not known any more, and counts for nobody.
    Forgotten(ContestNumber),
    /// The best players, the first one coming first, and what the player has done.
    Ranking {
        /// The best players.
        players: Vec<RankedPlayer>,
        /// The player.
        own: Standing,
    },
    /// The tournaments, each time something changes there.
    Tournaments(Vec<TournamentState>),
    /// Everything that the player has won, each time it changes.
    Prizes(Vec<Prize>),
    /// Seconds before the server closes for a while, or nothing once it no longer has to.
    Maintenance(Option<u32>),
}

impl WireMessage for ServerMessage {
    const LONGEST: usize = 512 * 1024;
}
