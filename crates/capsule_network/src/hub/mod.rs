//! What the computer of a player knows of the others, and what the server or this computer does for those of the parties it keeps.
//!
//! Nothing here goes to the network: what is said comes from it and goes to it as messages.

mod arrival;
mod given_ticks;
mod host_room;
mod peer_fault;
mod room_member;

pub use host_room::{HostRoom, Letter as RoomLetter};
pub use peer_fault::PeerFault;

#[cfg(feature = "transport")]
mod allowance;
#[cfg(feature = "transport")]
mod awaited;
#[cfg(feature = "transport")]
mod duel;
#[cfg(feature = "transport")]
mod errand;
#[cfg(feature = "transport")]
mod guest;
#[cfg(feature = "transport")]
mod hosted_party;
#[cfg(feature = "transport")]
mod house;
#[cfg(feature = "transport")]
mod letter;
#[cfg(feature = "transport")]
mod lookup;
#[cfg(feature = "transport")]
mod lookup_answer;
#[cfg(feature = "transport")]
mod own_player;
#[cfg(feature = "transport")]
mod pace;
#[cfg(feature = "transport")]
mod party_house;
#[cfg(feature = "transport")]
mod peer;
#[cfg(feature = "transport")]
mod player_hub;
#[cfg(feature = "transport")]
mod player_order;
#[cfg(feature = "transport")]
mod stay;

#[cfg(feature = "transport")]
pub use allowance::{Allowance, AllowanceRule};
#[cfg(feature = "transport")]
pub use errand::Errand;
#[cfg(feature = "transport")]
pub use letter::Letter;
#[cfg(feature = "transport")]
pub use lookup::Lookup;
#[cfg(feature = "transport")]
pub use lookup_answer::LookupAnswer;
#[cfg(feature = "transport")]
pub use own_player::OwnPlayer;
#[cfg(feature = "transport")]
pub use party_house::PartyHouse;
#[cfg(feature = "transport")]
pub use player_hub::PlayerHub;
#[cfg(feature = "transport")]
pub use player_order::PlayerOrder;
