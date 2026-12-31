use std::collections::BTreeMap;

use capsule_network::message::{GamePast, SharedData};
use capsule_network::room::RoomPlace;
use capsule_network::service::Contest;
use capsule_screen::saved::SavedData;
use rhai::Dynamic;

use crate::activity::SessionPast;
use crate::audio::SoundsPast;

/// Where a game of a party begins for a computer.
#[derive(Debug)]
pub enum RoomOrigin {
    /// At its start, with everybody.
    Start {
        /// What the luck comes from.
        seed: u64,
        /// What the players have brought of what they keep.
        saves: BTreeMap<RoomPlace, SavedData>,
        /// What the players have shown each other, which a battle that counts for the server has nothing of.
        notes: BTreeMap<RoomPlace, Dynamic>,
        /// The battle that counts for the server, when this is what the game is for.
        contest: Option<Contest>,
    },
    /// Where the others already were some time ago.
    Past {
        /// What the others have played by then.
        game: Box<GamePast>,
        /// The game by then.
        session: Box<SessionPast>,
        /// Who speaks by then.
        sounds: SoundsPast,
        /// What the player brings, which the others already have.
        offer: SharedData,
    },
}
