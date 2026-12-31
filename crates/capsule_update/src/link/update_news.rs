use std::path::PathBuf;

use crate::release::VersionNumber;

/// What the player is told of the next release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateNews {
    /// Its number.
    pub number: VersionNumber,
    /// How far it is.
    pub step: UpdateStep,
    /// Whether what the player has asked last has failed, and can be asked again.
    pub has_failed: bool,
}

/// How far the next release is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStep {
    /// The player can have it.
    Offered {
        /// Bytes to download.
        size: u64,
    },
    /// It comes.
    Downloading {
        /// Bytes that are there.
        received: u64,
        /// Bytes to download.
        size: u64,
    },
    /// It waits for the player to start again.
    Ready,
    /// It takes the place of the former one.
    Placing,
    /// It is there, and starts with this program.
    Placed(PathBuf),
}
