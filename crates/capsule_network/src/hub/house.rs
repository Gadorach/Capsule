use crate::account::PublicKey;

/// The server that keeps the parties, as the computer of a player knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct House {
    /// What proves that it is the right one.
    pub key: PublicKey,
    /// Whether it has let the player in.
    pub is_there: bool,
    /// Whether it has been asked for a party that it has not told yet.
    pub is_asked: bool,
}

impl House {
    /// A server that is not reached yet.
    pub const fn new(key: PublicKey) -> Self {
        Self {
            key,
            is_there: false,
            is_asked: false,
        }
    }
}
