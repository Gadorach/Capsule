use capsule_network::link::LinkError;

use crate::store::StoreError;

/// The players cannot come in.
#[derive(Debug, thiserror::Error)]
pub enum DoorError {
    /// The network cannot be used.
    #[error("the players cannot come in")]
    Network(#[from] LinkError),
    /// The players cannot be remembered.
    #[error("the players cannot be remembered")]
    Store(#[from] StoreError),
}
