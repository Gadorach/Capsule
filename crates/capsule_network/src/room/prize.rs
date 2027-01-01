use serde::{Deserialize, Serialize};

use super::PrizeDigest;

/// A server prize named in a room offer. Its files travel separately.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Prize {
    /// The identifier of the mod.
    pub name: String,
    /// What sums up its files.
    pub digest: PrizeDigest,
}
