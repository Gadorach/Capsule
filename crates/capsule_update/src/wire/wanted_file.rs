use serde::{Deserialize, Serialize};

use crate::release::FileDigest;

/// A file that a copy of the game asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedFile {
    /// What it is known by.
    pub digest: FileDigest,
    /// The packed bytes that the copy already has, the next ones being those it waits for.
    pub from: u64,
}
