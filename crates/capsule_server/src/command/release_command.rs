use std::path::PathBuf;

use capsule_update::release::{PlatformName, ReleaseFolder, ReleasePlan, VersionNumber};
use clap::Args;
use tracing::info;

/// Bytes of a megabyte.
const MEGABYTE: f64 = 1e6;

/// Makes a release from a game that can be played.
#[derive(Debug, Clone, Args)]
pub struct ReleaseCommand {
    /// Folder of the game, every file of which goes in the release.
    ///
    /// The file that tells the players which release they have is written in it.
    #[arg(long, env = "CAPSULE_RELEASE_FROM")]
    from: PathBuf,
    /// Folder of the releases, which is `updates` in the folder where the server keeps everything it has.
    #[arg(long, env = "CAPSULE_RELEASE_TO")]
    to: PathBuf,
    /// Number of the release, such as `2026.12.30.2`, which has to be after the last one.
    #[arg(long, env = "CAPSULE_RELEASE_NUMBER")]
    number: VersionNumber,
    /// Kind of computer it is for.
    #[arg(long, env = "CAPSULE_RELEASE_PLATFORM", default_value = "windows-x86_64")]
    platform: PlatformName,
    /// File that starts the game, from its folder.
    #[arg(long, env = "CAPSULE_RELEASE_PROGRAM", default_value = "capsule.exe")]
    program: String,
}

impl ReleaseCommand {
    /// Makes the release, and removes the ones before.
    ///
    /// # Errors
    /// Fails when a file cannot be read or written, or when the release is not after the last one.
    pub fn run(self) -> anyhow::Result<()> {
        let releases = ReleaseFolder::new(self.to);
        let release = releases.add(&ReleasePlan {
            game: &self.from,
            number: self.number,
            platform: self.platform,
            program: self.program,
        })?;
        releases.tidy()?;
        let packed: u64 = release.files.values().map(|file| file.packed).sum();
        info!(
            "the release {} has {} files, and takes {:.1} MB to download",
            release.number,
            release.files.len(),
            packed as f64 / MEGABYTE,
        );
        Ok(())
    }
}
