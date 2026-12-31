//! What the computer of a player knows of the others, and what the server or this computer does for those of the parties it keeps.
//!
//! Nothing here goes to the network: what is said comes from it and goes to it as messages.

mod allowance;
mod arrival;
mod awaited;
mod duel;
mod errand;
mod given_ticks;
mod guest;
mod host_room;
mod hosted_party;
mod house;
mod letter;
mod lookup;
mod lookup_answer;
mod own_player;
mod pace;
mod party_house;
mod peer;
mod peer_fault;
mod player_hub;
mod player_order;
mod room_member;
mod stay;

pub use allowance::{Allowance, AllowanceRule};
pub use errand::Errand;
pub use letter::Letter;
pub use lookup::Lookup;
pub use lookup_answer::LookupAnswer;
pub use own_player::OwnPlayer;
pub use party_house::PartyHouse;
pub use peer_fault::PeerFault;
pub use player_hub::PlayerHub;
pub use player_order::PlayerOrder;
