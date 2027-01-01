//! What the computers of a room give to each other, all of which is checked once it comes.

mod known_content;
mod note_value;
mod player_tick;
mod room_offer;
mod shared_choices;

pub use capsule_content::library::VoiceLengths;
pub use known_content::KnownContent;
pub use note_value::note_value;
pub use player_tick::PlayerTick;
pub use room_offer::{RoomOffer, shared_parts};
use shared_choices::shared_choices;

pub type RoomContent = capsule_session::RoomContent<capsule_network::account::PublicKey>;
pub type RoomPast = capsule_session::RoomPast<capsule_network::account::PublicKey>;
