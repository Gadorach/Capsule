use serde::{Deserialize, Serialize};

use super::{ContestNumber, ContestReport, ServerSignIn, TournamentName};
use crate::account::{PlayerName, PublicKey};
use crate::fingerprint::Fingerprint;
use crate::friend::FriendBook;
use crate::message::WireMessage;

/// What a player asks the server, or tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerRequest {
    /// Who the player is, which comes before anything else.
    SignIn(Box<ServerSignIn>),
    /// Who has a name.
    Find(PlayerName),
    /// The friends of the player have changed.
    KeepFriends(FriendBook),
    /// The player looks for somebody to play a ranked battle with, whose game has to be the same.
    Seek(Box<Fingerprint>),
    /// The player does not look for anybody any more.
    StopSeeking,
    /// The player enters a tournament, whose others have to have the same game.
    Enter {
        /// The tournament.
        name: TournamentName,
        /// What the game of the player is made of.
        fingerprint: Box<Fingerprint>,
    },
    /// The player does not want to play a tournament any more, which is lost once it has started.
    Withdraw(TournamentName),
    /// The player is where a contest starts, and waits for the other one.
    Come(ContestNumber),
    /// Both players of a contest are there, and it starts.
    Start(ContestNumber),
    /// A contest is over.
    Report {
        /// The contest.
        number: ContestNumber,
        /// How it ends.
        report: ContestReport,
    },
    /// The player wants to see the ranking.
    Rank,
    /// Those who play with the player from now on, and who need what the player has won.
    Lend(Vec<PublicKey>),
}

impl WireMessage for PlayerRequest {
    const LONGEST: usize = 256 * 1024;
}
