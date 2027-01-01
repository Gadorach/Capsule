//! Being online, and playing with the players of other computers.

mod desk;
mod fingerprint;
mod known_server;
mod play;
mod room;
mod shared;
#[cfg(test)]
pub mod tests;

pub use desk::{DeskNotice, OnlineDesk};
pub use known_server::{meeting_place, server_address};
pub use play::{RoomNotice, SharedPlay};
pub use room::{RoomEnd, RoomOrigin, RoomStart};
#[cfg(test)]
pub(crate) use shared::PlayerTick;
