use serde::{Deserialize, Serialize};

use super::RoomPlace;
use crate::account::PlayerName;

/// A computer of a room, as the others see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomPlayer {
    /// Its place.
    pub place: RoomPlace,
    /// Name of who plays on it.
    pub name: PlayerName,
}
