use std::path::Path;

use super::{PlatformName, VersionNumber};

/// What a release is made from.
#[derive(Debug, Clone)]
pub struct ReleasePlan<'a> {
    /// The folder of a game that can be played, every file of which goes in the release.
    pub game: &'a Path,
    /// The number of the release.
    pub number: VersionNumber,
    /// The kind of computer it is for.
    pub platform: PlatformName,
    /// The file that starts the game, from its folder.
    pub program: String,
}
