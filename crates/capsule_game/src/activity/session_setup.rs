use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;
use capsule_screen::saved::SavedSlots;
use capsule_simulation::battle::UnitThreads;
use rhai::Map;

use super::{SessionPast, SharedGame};
use crate::battle::BattleSetup;
use crate::settings::SaveFiles;

/// What a game starts with.
#[derive(Debug)]
pub struct SessionSetup {
    /// Everything the game knows.
    pub library: Arc<ContentLibrary>,
    /// What the battle menu shows first.
    pub battle: BattleSetup,
    /// What the player does first.
    pub first: FirstActivity,
    /// What the player has kept, and what somebody who trades has.
    pub saved: SavedSlots,
    /// Where they are written, or nothing to write them nowhere.
    pub save_files: Option<SaveFiles>,
    /// What the luck comes from.
    pub seed: u64,
    /// Where the units of the battles think and act.
    pub threads: UnitThreads,
    /// Width and height of the window, in pixels.
    pub window: [u32; 2],
    /// What changes when other computers play the same game, or nothing when none does.
    pub shared: Option<SharedGame>,
}

/// What the player does first.
#[derive(Debug, Clone)]
pub enum FirstActivity {
    /// See a screen.
    Screen {
        /// The screen.
        screen: DefinitionId,
        /// What it is given.
        arguments: Map,
    },
    /// Fight.
    Battle {
        /// Whether nothing is shown over the battle.
        is_bare: bool,
    },
    /// Go on from where the computers of others were, the saves and the luck being those of then.
    Past(Box<SessionPast>),
}

impl FirstActivity {
    /// See a screen that is told nothing.
    pub fn screen(screen: DefinitionId) -> Self {
        Self::Screen {
            screen,
            arguments: Map::new(),
        }
    }
}
