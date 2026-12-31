use crate::exchange::InputFrame;
use crate::message::{GamePast, SharedData, StateDigest};

/// What a game asks of the link with the others.
#[derive(Debug, Clone)]
pub enum GameOrder {
    /// Give something to the others before they play.
    Bring(SharedData),
    /// Give what is played during the next tick.
    Play(InputFrame),
    /// Compare the state of the game with the others.
    Compare(StateDigest),
    /// Remember where those who come late take the game up.
    Keep(Box<GamePast>),
    /// Play with the others from now on, once everything they had played has been played again.
    Arrive,
}
