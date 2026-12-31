use serde::{Deserialize, Serialize};

use super::FileDigest;

/// A file of a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleasedFile {
    /// Its number of bytes.
    pub size: u64,
    /// The number of bytes that the server sends for it.
    pub packed: u64,
    /// What it is known by.
    pub digest: FileDigest,
}

impl ReleasedFile {
    /// Most bytes of a file.
    pub const LONGEST: u64 = 1024 * 1024 * 1024;

    /// Whether it takes no more room than a file can.
    pub(super) const fn is_bounded(&self) -> bool {
        self.size <= Self::LONGEST && self.packed <= Self::LONGEST
    }
}
