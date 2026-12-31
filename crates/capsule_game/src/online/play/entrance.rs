use capsule_network::account::PlayerName;
use capsule_network::room::RoomPlace;

/// Somebody who is about to play with everybody.
#[derive(Debug, Clone)]
pub(super) struct Entrance {
    /// Their place.
    pub(super) place: RoomPlace,
    /// The name.
    pub(super) name: PlayerName,
    /// Ticks that everybody plays before.
    pub(super) tick: u32,
}
