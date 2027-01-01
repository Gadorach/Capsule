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

#[cfg(feature = "transport")]
mod friend_message;
#[cfg(feature = "transport")]
mod greeting;
#[cfg(feature = "transport")]
mod guest_message;
#[cfg(feature = "transport")]
mod host_message;
#[cfg(feature = "transport")]
mod knock;
#[cfg(feature = "transport")]
mod peer_message;
#[cfg(feature = "transport")]
mod presence;
#[cfg(feature = "transport")]
mod refusal;
#[cfg(feature = "transport")]
mod sign_in_refusal;

#[cfg(feature = "transport")]
pub use friend_message::FriendMessage;
#[cfg(feature = "transport")]
pub use greeting::Greeting;
#[cfg(feature = "transport")]
pub use guest_message::GuestMessage;
#[cfg(feature = "transport")]
pub use host_message::HostMessage;
#[cfg(feature = "transport")]
pub use knock::Knock;
#[cfg(feature = "transport")]
pub use peer_message::PeerMessage;
#[cfg(feature = "transport")]
pub use presence::Presence;
#[cfg(feature = "transport")]
pub use refusal::Refusal;
#[cfg(feature = "transport")]
pub use sign_in_refusal::SignInRefusal;
