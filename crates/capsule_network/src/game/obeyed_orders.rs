use crate::message::GuestMessage;

/// What a game has asked for since the last time it was obeyed.
#[derive(Debug, Default)]
pub struct ObeyedOrders {
    /// What the computer that keeps the party is to be told, the last thing being that the player leaves.
    pub messages: Vec<GuestMessage>,
    /// Whether the player has left the game.
    pub leaves: bool,
}
