//! Who plays a game together, and where.

mod game_number;
mod member_note;
mod place_past;
mod prize;
mod prize_digest;
mod room_offer;
mod room_place;
#[cfg(feature = "transport")]
mod room_player;

pub use game_number::GameNumber;
pub use member_note::{MemberNote, MemberNoteError};
pub use place_past::PlacePast;
pub use prize::Prize;
pub use prize_digest::PrizeDigest;
pub use room_offer::{AgreementError, OfferError, RoomAgreement, RoomOffer};
pub use room_place::{RoomPlace, RoomPlaceError};
#[cfg(feature = "transport")]
pub use room_player::RoomPlayer;
