//! Accounts, friends and parties, and rooms where computers that are far from each other play the same game from the same inputs.
//!
//! The computers find each other and the server by their keys, so that no player opens a port or keeps a server.
//! The server keeps the parties, and passes what those of a room say to each other.
//! The computer of the player who gathers a party does it when there is no server, or when it is not reached.
//! Everything that comes from another computer is of a bounded size and is checked before it is used.

pub mod account;
pub mod directory;
pub mod exchange;
pub mod fingerprint;
pub mod friend;
pub mod game;
pub mod hub;
pub mod link;
pub mod lockstep;
pub mod meeting;
pub mod message;
pub mod party;
pub mod room;
pub mod service;
