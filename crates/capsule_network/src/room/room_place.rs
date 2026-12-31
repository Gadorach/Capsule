use serde::{Deserialize, Serialize};

/// Place of a computer in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct RoomPlace(u8);

/// A room does not have this place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a room has {} places, and none at {place}", RoomPlace::COUNT)]
pub struct RoomPlaceError {
    /// The position asked for.
    pub place: u8,
}

impl RoomPlace {
    /// Computers that a room holds.
    pub const COUNT: usize = 16;
    /// The place of whoever has made the room.
    pub const HOST: Self = Self(0);

    /// Every place, in order.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..).take(Self::COUNT).map(Self)
    }

    /// Position of the place, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

impl TryFrom<u8> for RoomPlace {
    type Error = RoomPlaceError;

    fn try_from(place: u8) -> Result<Self, Self::Error> {
        if usize::from(place) < Self::COUNT {
            Ok(Self(place))
        } else {
            Err(RoomPlaceError { place })
        }
    }
}

impl From<RoomPlace> for u8 {
    fn from(place: RoomPlace) -> Self {
        place.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_has_a_few_places() {
        assert!(RoomPlace::all().map(RoomPlace::index).eq(0..16));
        assert_eq!(RoomPlace::try_from(0), Ok(RoomPlace::HOST));
        assert_eq!(RoomPlace::try_from(16), Err(RoomPlaceError { place: 16 }));
    }
}
