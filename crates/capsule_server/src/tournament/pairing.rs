use capsule_network::account::PublicKey;
use serde::{Deserialize, Serialize};

/// A match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Pairing {
    /// The players, a place being empty when nobody is there yet, or at all.
    pub players: [Option<PublicKey>; 2],
    /// Which one goes on.
    pub winner: Option<usize>,
}
