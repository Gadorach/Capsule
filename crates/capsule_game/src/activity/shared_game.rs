use std::collections::BTreeMap;

use capsule_content::definition::common::DefinitionId;
use capsule_screen::input::PortNames;
use capsule_screen::saved::SavedSlots;

use super::{FirstActivity, SaveKeeper, SessionPast};

/// What a game has when other computers play it too.
#[derive(Debug, Clone, Default)]
pub struct SharedGame {
    /// Position of the controller of the player of this computer.
    pub port: usize,
    /// Screens shown instead of others.
    pub instead: BTreeMap<DefinitionId, DefinitionId>,
    /// Where the save of the first player goes, on the computer of that player alone.
    pub keeper: Option<SaveKeeper>,
    /// Those who play.
    pub names: PortNames,
    /// Whether the game tells where those who come late can go on from.
    pub tells_past: bool,
}

/// What a shared game starts with, the same on every computer but for what is shown there.
#[derive(Debug, Clone)]
pub struct SharedStart {
    /// What the players do first.
    pub first: FirstActivity,
    /// What everybody has brought.
    pub saved: SavedSlots,
    /// What the luck comes from.
    pub seed: u64,
    /// What this computer has of its own.
    pub game: SharedGame,
}

impl SharedStart {
    /// Goes on from where the computers of the others were, whose names are those of then.
    pub fn late(past: SessionPast, game: SharedGame) -> Self {
        Self {
            saved: past.saved.clone(),
            seed: past.seed,
            game: SharedGame {
                names: past.names.clone(),
                ..game
            },
            first: FirstActivity::Past(Box::new(past)),
        }
    }
}
