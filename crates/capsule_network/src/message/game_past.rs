use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::SharedData;
use crate::room::{PlacePast, RoomPlace};

/// Where a game can be taken up by somebody who comes into it late, who plays again everything that comes after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GamePast {
    /// What the game goes on from, which only the game reads.
    pub data: SharedData,
    /// Ticks everybody has played by then.
    pub tick: u32,
    /// How many players the game has a place for, or 0 when nobody can come late.
    pub seats: u8,
    /// Those who play by then.
    pub places: BTreeMap<RoomPlace, PlacePast>,
}

impl GamePast {
    /// The tick that somebody has played or will play with their first input, if they are there.
    #[must_use]
    pub fn first_tick(&self, place: RoomPlace) -> Option<u32> {
        let past = self.places.get(&place)?;
        let next = self.tick.saturating_add(past.quiet);
        Some(next.saturating_sub(past.given))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_tick_of_somebody_does_not_change() {
        let first = |tick, quiet, given| {
            let past = GamePast {
                data: SharedData::pack(&[]).expect("nothing"),
                tick,
                seats: 4,
                places: BTreeMap::from([(RoomPlace::HOST, PlacePast { quiet, given })]),
            };
            assert_eq!(past.first_tick(RoomPlace::try_from(1).expect("a place")), None);
            past.first_tick(RoomPlace::HOST)
        };
        assert_eq!(first(0, 3, 0), Some(3));
        assert_eq!(first(2, 1, 0), Some(3));
        assert_eq!(first(100, 0, 97), Some(3));
    }
}
