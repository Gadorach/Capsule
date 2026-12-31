use serde::{Deserialize, Serialize};

use crate::account::PublicKey;

/// Another player whom the player does not want as a friend any more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartedPlayer {
    /// What the computers know them by.
    pub key: PublicKey,
    /// Whether their computer knows it.
    pub is_told: bool,
}
