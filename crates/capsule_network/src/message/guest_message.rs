use serde::{Deserialize, Serialize};

use super::{GamePast, SharedData, StateDigest};
use crate::account::{PlayerName, PublicKey};
use crate::fingerprint::Fingerprint;
use crate::party::MemberNote;
use crate::room::GameNumber;

/// What a player tells the computer that keeps their party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GuestMessage {
    /// The player wants the server to keep a party that others can come into, and leaves the one where they were.
    Gather {
        /// What the game of the player is made of.
        fingerprint: Box<Fingerprint>,
        /// Whether the player waits for the others to play.
        is_ready: bool,
        /// What the player shows the others.
        note: MemberNote,
    },
    /// Whether the player waits for the others to play.
    Ready(bool),
    /// What the player shows the others from now on.
    Note(MemberNote),
    /// Whether everybody may come into the party, which only its first player tells the server.
    Show(bool),
    /// The player wants the server to tell which parties everybody may come into, their game being made of this.
    AskParties(Box<Fingerprint>),
    /// The player has asked somebody to come, whom the first player of the party lets in even when they have been sent away.
    Invite(PublicKey),
    /// Somebody leaves the party and does not come back by themselves, which only its first player asks.
    Expel(PublicKey),
    /// A friend of the player is about to come.
    LetIn {
        /// What the computers know the friend by.
        player: PublicKey,
        /// The name of the friend.
        name: PlayerName,
        /// Whether the server that has given a battle to both has compared their games.
        has_same_game: bool,
    },
    /// The party plays, which only its first player asks.
    Start,
    /// The player leaves the party.
    Leave,
    /// Whether the player wants to come into the game that goes on.
    Enter(bool),
    /// The player has played again what the others had played, and plays with them from now on.
    Arrive(GameNumber),
    /// The player gives something to the others before they play.
    Bring {
        /// The game.
        game: GameNumber,
        /// What is given.
        data: SharedData,
    },
    /// The game can be taken up from somewhere else by those who come late, which only the first of those who play tells.
    Keep {
        /// The game.
        game: GameNumber,
        /// Where it is taken up.
        past: Box<GamePast>,
    },
    /// The player compares the state of the game with the others.
    Compare {
        /// The game.
        game: GameNumber,
        /// Its state on this computer.
        state: StateDigest,
    },
    /// The player leaves a game, but not the party.
    LeaveGame(GameNumber),
}
