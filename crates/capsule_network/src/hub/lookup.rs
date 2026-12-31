use crate::account::{PlayerName, PublicKey};

/// Something that only whoever keeps the names tells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lookup {
    /// Who has a name.
    Find(PlayerName),
    /// Whether another player has the name they give.
    Check {
        /// The name.
        name: PlayerName,
        /// The other player.
        key: PublicKey,
    },
}
