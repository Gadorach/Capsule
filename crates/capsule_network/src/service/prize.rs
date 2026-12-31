use serde::{Deserialize, Serialize};

use super::PrizeDigest;

/// Something that only a server gives: a mod whose files stay in the memory of the computers that play with it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Prize {
    /// The identifier of the mod.
    pub name: String,
    /// What sums up its files.
    pub digest: PrizeDigest,
}
