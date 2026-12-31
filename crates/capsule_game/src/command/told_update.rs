use capsule_update::link::{UpdateNews, UpdateStep};
use capsule_update::release::{VersionNumber, VersionNumberError};
use clap::ValueEnum;

/// Version of the game in the pictures.
const OWN_VERSION: &str = "2026.12.30.1";
/// The one that comes after it.
const NEXT_VERSION: &str = "2026.12.31.1";
/// Bytes of the next version, and those that are there while it comes.
const SIZE: u64 = 48_000_000;
const RECEIVED: u64 = 21_600_000;

/// What a picture tells of the next version, which no server is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ToldUpdate {
    /// It can be downloaded.
    Offered,
    /// It comes.
    Downloading,
    /// It has not come.
    Failed,
    /// It waits for the player.
    Ready,
}

impl ToldUpdate {
    /// Version of the game.
    ///
    /// # Errors
    /// Fails when its number is not valid.
    pub fn own_version() -> Result<VersionNumber, VersionNumberError> {
        OWN_VERSION.parse()
    }

    /// What is told.
    ///
    /// # Errors
    /// Fails when the number of the next version is not valid.
    pub fn news(self) -> Result<UpdateNews, VersionNumberError> {
        Ok(UpdateNews {
            number: NEXT_VERSION.parse()?,
            step: match self {
                Self::Offered | Self::Failed => UpdateStep::Offered { size: SIZE },
                Self::Downloading => UpdateStep::Downloading {
                    received: RECEIVED,
                    size: SIZE,
                },
                Self::Ready => UpdateStep::Ready,
            },
            has_failed: self == Self::Failed,
        })
    }
}
