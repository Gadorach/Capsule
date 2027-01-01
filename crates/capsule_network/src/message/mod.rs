//! What the computers say to each other.

mod game_past;
mod guest_update;
mod host_update;
mod input_log;
mod message_error;
mod peer_update;
mod shared_data;
mod state_digest;
mod wire;

pub use game_past::GamePast;
pub use guest_update::GuestUpdate;
pub use host_update::HostUpdate;
pub use input_log::{InputLog, InputLogError};
pub use message_error::MessageError;
pub use peer_update::PeerUpdate;
pub use shared_data::{SharedData, SharedDataError};
pub use state_digest::StateDigest;
pub use wire::{WireMessage, read, written};

/// Protocol and message version of the connection between players.
pub const PEER_PROTOCOL: &[u8] = b"capsule/7";

#[cfg(feature = "peer-messages")]
mod friend_message;
#[cfg(feature = "peer-messages")]
mod friend_tie;
#[cfg(feature = "peer-messages")]
mod greeting;
#[cfg(feature = "peer-messages")]
mod guest_message;
#[cfg(feature = "peer-messages")]
mod host_message;
#[cfg(feature = "peer-messages")]
mod knock;
#[cfg(feature = "peer-messages")]
mod peer_message;
#[cfg(feature = "peer-messages")]
mod presence;
#[cfg(feature = "peer-messages")]
mod refusal;
#[cfg(feature = "accounts")]
mod sign_in_refusal;

#[cfg(feature = "peer-messages")]
pub use friend_message::FriendMessage;
#[cfg(feature = "peer-messages")]
pub use friend_tie::FriendTie;
#[cfg(feature = "peer-messages")]
pub use greeting::Greeting;
#[cfg(feature = "peer-messages")]
pub use guest_message::GuestMessage;
#[cfg(feature = "peer-messages")]
pub use host_message::HostMessage;
#[cfg(feature = "peer-messages")]
pub use knock::Knock;
#[cfg(feature = "peer-messages")]
pub use peer_message::PeerMessage;
#[cfg(feature = "peer-messages")]
pub use presence::Presence;
#[cfg(feature = "peer-messages")]
pub use refusal::Refusal;
#[cfg(feature = "accounts")]
pub use sign_in_refusal::SignInRefusal;
