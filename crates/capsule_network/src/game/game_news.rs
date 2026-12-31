use std::time::Duration;

use crate::account::PlayerName;
use crate::exchange::InputFrame;
use crate::message::{GamePast, SharedData, StateDigest};
use crate::room::RoomPlace;

/// What a computer learns of the game it plays with others.
#[derive(Debug)]
pub enum GameNews {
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
    /// The game goes on already, and the player plays again everything that comes after a moment.
    Past {
        /// The game at that moment.
        past: Box<GamePast>,
        /// The longest way from one computer to another.
        trip: Duration,
    },
    /// Everything that was played before the player came has been told.
    PastTold,
    /// Somebody comes into the game, who may be the player of this computer.
    Entered {
        /// Their place.
        place: RoomPlace,
        /// The name.
        name: PlayerName,
        /// Ticks that everybody plays before.
        tick: u32,
    },
    /// Another computer has played for some more ticks.
    Played {
        /// Its place.
        place: RoomPlace,
        /// What it has played.
        frames: Vec<InputFrame>,
    },
    /// Another computer has left the game.
    Left {
        /// Its place.
        place: RoomPlace,
        /// The number of ticks it has given what it plays for, all of which come.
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
