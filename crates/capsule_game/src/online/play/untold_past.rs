use std::collections::BTreeMap;

use capsule_network::room::{PlacePast, RoomPlace};

use crate::activity::SessionPast;
use crate::audio::SoundsPast;

/// Where those who come late can take the game up, before anybody is told.
#[derive(Debug, Clone)]
pub(super) struct UntoldPast {
    /// The game right before its last screen.
    pub(super) session: SessionPast,
    /// Who speaks by then.
    pub(super) sounds: SoundsPast,
    /// Ticks everybody has played by then.
    pub(super) tick: u32,
    /// Those who play by then.
    pub(super) places: BTreeMap<RoomPlace, PlacePast>,
}
