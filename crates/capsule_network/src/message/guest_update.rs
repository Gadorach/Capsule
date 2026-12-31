use serde::{Deserialize, Serialize};

use crate::exchange::InputRun;
use crate::room::{GameNumber, RoomPlace};

/// What a player repeats to the computer that keeps the party as long as they play, any of which may be lost.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GuestUpdate {
    /// The game.
    pub game: GameNumber,
    /// How many times the player has been told that somebody came into the game.
    pub entrances: u32,
    /// What the player plays, from the first tick the other computer has not told it had.
    pub own: InputRun,
    /// How many ticks of each of the others the player has.
    pub heard: [u32; RoomPlace::COUNT],
}
