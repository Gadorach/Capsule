//! Who a player is for the others, and how their computer proves it.

#[cfg(feature = "accounts")]
mod account_key;
pub mod digits;
#[cfg(feature = "accounts")]
mod password;
mod player_name;
mod public_key;
mod vow;

#[cfg(feature = "accounts")]
pub use account_key::{AccountKey, AccountKeyError};
#[cfg(feature = "accounts")]
pub use password::{Password, PasswordError};
pub use player_name::{PlayerName, PlayerNameError};
pub use public_key::{PublicKey, PublicKeyError};
pub use vow::{Vow, VowError};
