use capsule_network::account::PlayerName;

use crate::store::StoreError;

/// Something that the owner of the server asks is not done.
#[derive(Debug, thiserror::Error)]
pub enum OrderError {
    /// Nobody has the name.
    #[error("no account is named {name}")]
    UnknownPlayer {
        /// The name.
        name: PlayerName,
    },
    /// Nothing that can be given has the name.
    #[error("no prize is named `{name}`")]
    UnknownPrize {
        /// The name.
        name: String,
    },
    /// The players cannot be remembered.
    #[error("the players cannot be remembered")]
    Store(#[from] StoreError),
}
