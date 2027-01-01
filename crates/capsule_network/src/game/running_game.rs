use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

use super::GameNews;
use super::game_order::GameOrder;
use super::obeyed_orders::ObeyedOrders;
use crate::exchange::{GameExchange, InputBookError};
use crate::message::{GamePast, GuestMessage, GuestUpdate, HostUpdate, InputLog, InputLogError};
use crate::room::{GameNumber, RoomPlace};

/// The side of the link of a game that talks to the others.
#[derive(Debug)]
pub struct GameSide {
    pub orders: Receiver<GameOrder>,
    pub news: Sender<GameNews>,
}

/// A game that a computer plays with others, as far as the computer that keeps the party goes.
#[derive(Debug)]
pub struct RunningGame {
    number: GameNumber,
    side: GameSide,
    exchange: GameExchange,
}

impl RunningGame {
    /// Nobody has played yet.
    pub fn new(number: GameNumber, side: GameSide) -> Self {
        Self {
            number,
            side,
            exchange: GameExchange::default(),
        }
    }

    /// What tells it from the other games of the party.
    pub const fn number(&self) -> GameNumber {
        self.number
    }

    /// Obeys the game.
    pub fn obey(&mut self) -> Result<ObeyedOrders, InputBookError> {
        let game = self.number;
        let mut obeyed = ObeyedOrders::default();
        loop {
            let message = match self.side.orders.try_recv() {
                Ok(GameOrder::Bring(data)) => GuestMessage::Bring { game, data },
                Ok(GameOrder::Compare(state)) => GuestMessage::Compare { game, state },
                Ok(GameOrder::Arrive) => GuestMessage::Arrive(game),
                Ok(GameOrder::Keep(past)) => GuestMessage::Keep { game, past },
                Ok(GameOrder::Play(frame)) => {
                    self.exchange.play(frame)?;
                    continue;
                }
                Err(TryRecvError::Empty) => return Ok(obeyed),
                Err(TryRecvError::Disconnected) => {
                    obeyed.leaves = true;
                    obeyed.messages.push(GuestMessage::LeaveGame(game));
                    return Ok(obeyed);
                }
            };
            obeyed.messages.push(message);
        }
    }

    /// Uses what the others repeat, unless it comes late from another game.
    pub fn receive(&mut self, update: HostUpdate) {
        for (place, frames) in self.exchange.receive(self.number, update) {
            self.tell(GameNews::Played { place, frames });
        }
    }

    /// Takes the game up where somebody who comes late does, what was played since then being about to come.
    pub fn take_up(&mut self, past: GamePast, entrances: u32, trip: Duration) {
        self.exchange.take_up(&past, entrances);
        self.tell(GameNews::Past {
            past: Box::new(past),
            trip,
        });
    }

    /// Uses a part of what somebody has played before the player came.
    pub fn read_log(&mut self, place: RoomPlace, log: &InputLog) -> Result<(), InputLogError> {
        if let Some(frames) = self.exchange.read_log(place, log)? {
            self.tell(GameNews::Played { place, frames });
        }
        Ok(())
    }

    /// Everything that was played before the player came has been told.
    pub fn know_past(&self) {
        self.tell(GameNews::PastTold);
    }

    /// Somebody comes into the game.
    pub fn enter(&mut self, place: RoomPlace) {
        self.exchange.enter(place);
    }

    /// What the others are to be told at a moment of what is played, if anything is.
    pub fn update(&mut self, now: Duration) -> Option<GuestUpdate> {
        self.exchange.update(self.number, now)
    }

    /// Tells something to the game.
    pub fn tell(&self, news: GameNews) {
        // The game has left when nobody listens, which its orders tell too.
        let _ = self.side.news.send(news);
    }
}
