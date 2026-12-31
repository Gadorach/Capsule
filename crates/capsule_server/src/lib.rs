//! The server of the players who meet online.
//!
//! It keeps who has which name, the friends of everybody, the ranking, the tournaments and what they give.
//! It never plays: the computers of the players do it together, and both tell the server how it ends.
//! The players find it by its key wherever it runs, so that nobody has to open a port for it.

pub mod command;
pub mod console;
pub mod contest;
pub mod door;
pub mod hall;
pub mod prize;
pub mod settings;
pub mod store;
pub mod tournament;
pub mod update;
