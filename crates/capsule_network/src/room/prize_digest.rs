use std::fmt;

use serde::{Deserialize, Serialize};
#[cfg(feature = "peer-messages")]
use sha2::{Digest as _, Sha256};

/// Sums up the files of a prize, so that everybody who plays with it has the same ones.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PrizeDigest([u8; Self::BYTES]);

impl PrizeDigest {
    /// Bytes of a digest.
    pub const BYTES: usize = 32;

    /// Sums up the files of a prize as they are sent.
    #[cfg(feature = "peer-messages")]
    #[must_use]
    pub fn of(packed: &[u8]) -> Self {
        Self(Sha256::digest(packed).into())
    }
}

impl fmt::Display for PrizeDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(formatter, "{byte:02x}"))
    }
}

impl fmt::Debug for PrizeDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "PrizeDigest({self})")
    }
}
