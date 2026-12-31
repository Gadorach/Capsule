use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{GamePast, InputLog, SharedData, StateDigest};
use crate::account::{PlayerName, PublicKey};
use crate::party::{PartyState, PublicParty};
use crate::room::{GameNumber, RoomPlace, RoomPlayer};

/// What the computer that keeps a party tells those who are there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HostMessage {
    /// This is the server, which keeps a party for those who ask for it and has let the player in.
    Here,
    /// Everybody in the party, each time something changes there, and first to let a player in.
    Party(PartyState),
    /// The friend of a player can come.
    Open(PublicKey),
    /// The party is over.
    Over,
    /// The first player of the party has sent the player away.
    Expelled,
    /// The parties of the server that everybody may come into, the newest first.
    Parties(Vec<PublicParty>),
    /// The party is about to play, or the player comes into the game it plays, for which each computer has something to give.
    Gathering {
        /// The game.
        game: GameNumber,
        /// The place of the computer.
        place: RoomPlace,
        /// Everybody who plays.
        players: Vec<RoomPlayer>,
    },
    /// Another computer has given something.
    Brought {
        /// Its place.
        place: RoomPlace,
        /// What it gives.
        data: SharedData,
    },
    /// Everybody starts to play.
    Starting {
        /// The longest way from one computer to another.
        trip: Duration,
    },
    /// What somebody who comes late takes the game up from.
    Past {
        /// The game by then.
        past: Box<GamePast>,
        /// How many times somebody has come into the game, those the player is about to be told left out.
        entrances: u32,
        /// The longest way from one computer to another.
        trip: Duration,
    },
    /// A part of what somebody has played since then.
    Log {
        /// Their place.
        place: RoomPlace,
        /// What they have played.
        log: InputLog,
    },
    /// All the parts have come.
    PastTold,
    /// Somebody comes into the game, who has given what the others need.
    Entered {
        /// Their place.
        place: RoomPlace,
        /// The name.
        name: PlayerName,
        /// Ticks that everybody plays before, none of which anybody has gone beyond.
        tick: u32,
    },
    /// Another computer has left the game.
    Left {
        /// Its place.
        place: RoomPlace,
        /// The number of ticks it has given what it plays for, all of which come to everybody.
        ticks: u32,
    },
    /// The state of the game of another computer.
    Compared {
        /// Its place.
        place: RoomPlace,
        /// The state.
        state: StateDigest,
    },
    /// The game is over before anybody has played it.
    Cancelled,
}
