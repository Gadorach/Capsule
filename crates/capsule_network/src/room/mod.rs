//! Who plays a game together, and where.

mod game_number;
mod place_past;
mod room_place;
mod room_player;

pub use game_number::GameNumber;
pub use place_past::PlacePast;
pub use room_place::{RoomPlace, RoomPlaceError};
pub use room_player::RoomPlayer;
