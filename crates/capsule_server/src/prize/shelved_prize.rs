use std::collections::BTreeMap;
use std::sync::Arc;

use capsule_network::service::PrizeDigest;

/// Something that a tournament gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelvedPrize {
    /// What sums up its files.
    pub digest: PrizeDigest,
    /// What the players read, by language.
    pub titles: BTreeMap<String, String>,
    /// Its files as they are sent.
    pub packed: Arc<[u8]>,
}
