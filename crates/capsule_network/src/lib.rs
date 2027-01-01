//! Accounts, friends and parties, and rooms where computers that are far from each other play the same game from the same inputs.
//!
//! The computers find each other and the server by their keys, so that no player opens a port or keeps a server.
//! The server keeps the parties, and passes what those of a room say to each other.
//! The computer of the player who gathers a party does it when there is no server, or when it is not reached.
//! Everything that comes from another computer is of a bounded size and is checked before it is used.
//!
//! Disable the default `transport` feature to use the same input exchange,
//! lockstep clock, late-join data and state comparisons without opening sockets.
//! `peer-messages` adds the ordered message codecs and party data. Decoding
//! a message does not authenticate its sender.

#[cfg(feature = "peer-messages")]
pub mod account;
#[cfg(feature = "direct")]
pub mod direct;
#[cfg(feature = "transport")]
pub mod directory;
pub mod exchange;
#[cfg(feature = "peer-messages")]
pub mod fingerprint;
#[cfg(feature = "accounts")]
pub mod friend;
#[cfg(feature = "transport")]
pub mod game;
#[cfg(feature = "peer-messages")]
pub mod hub;
#[cfg(feature = "transport")]
pub mod link;
pub mod lockstep;
#[cfg(feature = "transport")]
pub mod meeting;
pub mod message;
#[cfg(feature = "peer-messages")]
pub mod party;
pub mod room;
#[cfg(feature = "accounts")]
pub mod service;
