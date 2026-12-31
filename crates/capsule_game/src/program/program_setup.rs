use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use capsule_audio::mixer::Levels;
use capsule_content::definition::common::DefinitionId;

use super::SessionSource;
use crate::activity::SessionSetup;
use crate::editor::EditorFolders;
use crate::interface::InterfaceTexts;
use crate::launcher::LauncherSetup;
use crate::settings::{OnlineSettings, PlayerSettings, UserFolder};

/// What the program starts with.
#[derive(Debug)]
pub struct ProgramSetup {
    /// Makes a game of a disc.
    pub loader: SessionLoader,
    /// The disc, if it is known.
    pub disc: Option<PathBuf>,
    /// The title screen.
    pub title: DefinitionId,
    /// The texts that do not come from the disc.
    pub texts: InterfaceTexts,
    /// What the game remembers.
    pub settings: PlayerSettings,
    /// Where the game remembers it, or nothing to remember nothing.
    pub folder: Option<UserFolder>,
    /// Where the editor of the menus writes.
    pub editor: EditorFolders,
    /// How loud the game is, or nothing to play without any sound.
    pub levels: Option<Levels>,
    /// Where the player meets the others.
    pub online: OnlineSettings,
    /// What comes before the game.
    pub launcher: LauncherSetup,
}

/// Makes games.
#[derive(Clone)]
pub struct SessionLoader(Arc<Load>);

type Load = dyn Fn(SessionSource) -> anyhow::Result<SessionSetup> + Send + Sync;

impl SessionLoader {
    /// Uses a function that can be called by any thread.
    pub fn new(load: impl Fn(SessionSource) -> anyhow::Result<SessionSetup> + Send + Sync + 'static) -> Self {
        Self(Arc::new(load))
    }

    /// Makes the game.
    ///
    /// # Errors
    /// Fails when the disc or the content cannot be used.
    pub fn load(&self, source: SessionSource) -> anyhow::Result<SessionSetup> {
        (self.0)(source)
    }
}

impl fmt::Debug for SessionLoader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("SessionLoader").finish_non_exhaustive()
    }
}
