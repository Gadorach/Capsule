use std::path::PathBuf;

use capsule_update::download::UpdateSource;
use capsule_update::link::UpdateNews;
use capsule_update::placing::GameFolder;
use capsule_update::release::VersionNumber;

use super::LauncherLook;

/// What comes before the game.
#[derive(Debug, Clone)]
pub struct LauncherSetup {
    /// Whether the game starts without waiting for the player, who only sees what prevents it.
    pub is_skipped: bool,
    /// How it is drawn.
    pub look: LauncherLook,
    /// What lets several computers play together, whose modes are among the mods.
    pub multiplayer: PathBuf,
    /// Folders of the mods.
    pub mods: Vec<PathBuf>,
    /// Version of this copy, if it has one.
    pub version: Option<VersionNumber>,
    /// Where its next version comes from, if it can have one.
    pub updates: Option<UpdatePlace>,
}

/// Where the next version of the game comes from.
#[derive(Debug, Clone)]
pub enum UpdatePlace {
    /// The server, which has the files that this copy lacks.
    Server {
        /// The copy.
        game: GameFolder,
        /// The server.
        source: UpdateSource,
    },
    /// Nothing at all: the player is told this, for its picture.
    Told(UpdateNews),
}

#[cfg(test)]
impl LauncherSetup {
    /// One that starts the game at once, or not, with the files shipped with the game and no other mod.
    pub fn tested(is_skipped: bool) -> Self {
        use capsule_content::library::ContentPaths;

        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        Self {
            is_skipped,
            look: LauncherLook::read(&content).expect("a valid look"),
            multiplayer: ContentPaths::multiplayer_of(&content),
            mods: Vec::new(),
            version: None,
            updates: None,
        }
    }
}
