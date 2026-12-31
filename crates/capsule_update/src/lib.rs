//! The releases of the game: how the server gives them, and how a copy of the game takes the next one.
//!
//! A copy knows its release by the file `version.toml` beside its program, which lists every file of the release.
//! It asks the server for the last one, and downloads only the files that are not the same.
//! They wait in a folder of their own until all of them are there, then all of them are placed at once or none is.
//! What the player has made or changed stays as it is.

pub mod download;
pub mod link;
pub mod placing;
pub mod release;
pub mod wire;
