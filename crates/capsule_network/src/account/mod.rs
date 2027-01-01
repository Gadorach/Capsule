//! Who a player is for the others, and how their computer proves it.

#[cfg(feature = "transport")]
mod account_key;
pub mod digits;
#[cfg(feature = "transport")]
mod password;
mod player_name;
mod public_key;
mod vow;

#[cfg(feature = "transport")]
pub use account_key::{AccountKey, AccountKeyError};
#[cfg(feature = "transport")]
pub use password::{Password, PasswordError};
pub use player_name::{PlayerName, PlayerNameError};
pub use public_key::{PublicKey, PublicKeyError};
pub use vow::{Vow, VowError};
