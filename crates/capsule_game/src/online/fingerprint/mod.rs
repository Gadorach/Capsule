//! What a game is made of, which has to be the same on every computer of a room.

mod content_digest;
mod fingerprint_error;
mod game_fingerprint;

pub use fingerprint_error::FingerprintError;
pub use game_fingerprint::{changes_battles, fingerprint};
