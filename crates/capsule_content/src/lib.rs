//! Every definition of the game as data: the disc import, the mods and their layering.
//!
//! A definition is a TOML table found in one of three layers, each one completing the previous:
//! the files shipped with the game, the definitions read from the player's disc, then the mods.

pub mod asset;
pub mod definition;
pub mod folder;
pub mod import;
pub mod layer;
pub mod library;
pub mod modification;
pub mod place;
