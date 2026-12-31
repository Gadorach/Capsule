use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::exchange::InputRun;
use crate::room::{GameNumber, RoomPlace};

/// What the computer that keeps a party repeats to a player as long as they play, any of which may be lost.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct HostUpdate {
    /// The game.
    pub game: GameNumber,
    /// How many times somebody has come into the game, all of which the player is told before they can use what the others play.
    pub entrances: u32,
    /// How many ticks of the player it has.
    pub heard: u32,
    /// What the others play, some of which the player may already have.
    pub others: BTreeMap<RoomPlace, InputRun>,
}
