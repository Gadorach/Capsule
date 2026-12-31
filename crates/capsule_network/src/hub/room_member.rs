use std::time::Duration;

use super::arrival::Arrival;
use super::given_ticks::GivenTicks;
use crate::account::PublicKey;
use crate::exchange::InputBook;
use crate::message::SharedData;
use crate::room::{RoomPlace, RoomPlayer};

/// A computer of a room, as the one that keeps the party knows it.
#[derive(Debug)]
pub struct RoomMember {
    /// What the computers know the player by, or nothing once they have left while the others play.
    pub player_id: Option<PublicKey>,
    /// What the others see of it.
    pub player: RoomPlayer,
    /// What it gives to the others.
    pub data: Option<SharedData>,
    /// What it plays.
    pub book: InputBook,
    /// How many ticks of each place it is given.
    pub given: [GivenTicks; RoomPlace::COUNT],
    /// Whether it has not been told what is new.
    pub is_behind: bool,
    /// When it has been told what the others play for the last time.
    pub told_at: Duration,
    /// How far it is when it comes into a game that goes on, or nothing once it plays.
    pub arrival: Option<Arrival>,
    /// The tick that its first input is played at, once it is known.
    pub first_tick: Option<u32>,
}

impl RoomMember {
    /// A computer that is in a room from the start.
    pub fn new(id: PublicKey, player: RoomPlayer) -> Self {
        Self {
            player_id: Some(id),
            player,
            data: None,
            book: InputBook::default(),
            given: [GivenTicks::default(); RoomPlace::COUNT],
            is_behind: false,
            told_at: Duration::ZERO,
            arrival: None,
            first_tick: None,
        }
    }

    /// A computer that comes into a game that goes on.
    pub fn late(id: PublicKey, player: RoomPlayer) -> Self {
        Self {
            arrival: Some(Arrival::default()),
            ..Self::new(id, player)
        }
    }

    /// Whether its player is there and plays.
    pub const fn plays(&self) -> bool {
        self.player_id.is_some() && self.arrival.is_none()
    }

    /// Whether it is told what happens in the game.
    pub fn hears(&self) -> bool {
        self.player_id.is_some() && self.arrival.as_ref().is_none_or(Arrival::hears)
    }

    /// How many ticks of a place it has.
    pub const fn heard(&self, place: RoomPlace) -> u32 {
        self.given[place.index()].heard()
    }
}
