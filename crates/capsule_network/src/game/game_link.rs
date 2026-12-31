use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use tokio::sync::Notify;

use super::GameNews;
use super::game_order::GameOrder;
use super::running_game::GameSide;
use crate::exchange::InputFrame;
use crate::message::{GamePast, SharedData, StateDigest};
use crate::room::{RoomPlace, RoomPlayer};

/// What ties a computer to those it plays with, whom it leaves once this is dropped.
#[derive(Debug)]
pub struct GameLink {
    place: RoomPlace,
    players: Vec<RoomPlayer>,
    orders: Sender<GameOrder>,
    /// Tells the link that there is an order.
    call: Arc<Notify>,
    news: Receiver<GameNews>,
}

impl GameLink {
    /// The link of a game, and its other side.
    pub(crate) fn open(place: RoomPlace, players: Vec<RoomPlayer>, call: Arc<Notify>) -> (Self, GameSide) {
        let (orders, obeyed) = channel();
        let (told, news) = channel();
        let link = Self {
            place,
            players,
            orders,
            call,
            news,
        };
        (
            link,
            GameSide {
                orders: obeyed,
                news: told,
            },
        )
    }

    /// Place of this computer.
    #[must_use]
    pub const fn place(&self) -> RoomPlace {
        self.place
    }

    /// Everybody who plays, this computer too.
    #[must_use]
    pub fn players(&self) -> &[RoomPlayer] {
        &self.players
    }

    /// Gives what the others need before they play, which is done once.
    pub fn bring(&self, data: SharedData) {
        self.order(GameOrder::Bring(data));
    }

    /// Gives what is played during the next tick.
    pub fn play(&self, frame: InputFrame) {
        self.order(GameOrder::Play(frame));
    }

    /// Compares the state of the game with the others.
    pub fn compare(&self, state: StateDigest) {
        self.order(GameOrder::Compare(state));
    }

    /// Tells where those who come late take the game up, which only the first one of those who play has to.
    pub fn keep(&self, past: GamePast) {
        self.order(GameOrder::Keep(Box::new(past)));
    }

    /// Plays with the others from now on, once everything they had played has been played again.
    pub fn arrive(&self) {
        self.order(GameOrder::Arrive);
    }

    fn order(&self, order: GameOrder) {
        // The news tell that nobody takes the orders any more.
        let _ = self.orders.send(order);
        self.call.notify_one();
    }

    /// Takes the oldest thing the game has not learnt yet, or nothing yet.
    ///
    /// # Errors
    /// Fails once the others are not heard any more.
    pub fn poll(&self) -> Result<Option<GameNews>, OthersLost> {
        match self.news.try_recv() {
            Ok(news) => Ok(Some(news)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(OthersLost),
        }
    }
}

/// Nothing comes any more from the other computers of a game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the others are not heard any more")]
pub struct OthersLost;
