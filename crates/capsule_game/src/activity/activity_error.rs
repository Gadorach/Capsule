use std::io;

use capsule_content::asset::AssetError;
use capsule_content::definition::common::{DefinitionId, InvalidDefinitionId};
use capsule_render::enlargement::EnlargementError;
use capsule_screen::player::PlayerError;
use capsule_screen::shelf::ShelfError;
use rhai::EvalAltResult;
use thiserror::Error;

use crate::background::Stopped;
use crate::battle::BattleViewError;

/// Why the game cannot go on.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ActivityError {
    /// A screen fails.
    #[error(transparent)]
    Screen(#[from] PlayerError),
    /// A model that has changed cannot be shown on a screen.
    #[error(transparent)]
    Scene(#[from] ShelfError),
    /// A battle fails.
    #[error(transparent)]
    Battle(#[from] BattleViewError),
    /// The rules of a chosen battle do not exist.
    #[error("the rules `{rules}` do not exist")]
    UnknownRules {
        /// The rules.
        rules: DefinitionId,
    },
    /// The screen over a chosen battle has no valid name.
    #[error("the screen over a chosen battle has no valid name")]
    ChosenScreen(#[source] InvalidDefinitionId),
    /// A screen closes although no other one waits for it.
    #[error("no screen waits for the one that closes")]
    NothingWaits,
    /// A screen cannot be told what happens in the battle under it.
    #[error("cannot tell the screen about the battle")]
    Report(#[source] Box<EvalAltResult>),
    /// The network that makes the pictures larger cannot be read.
    #[error("cannot read the network that makes the pictures larger")]
    UnreadableNetwork(#[source] AssetError),
    /// The network cannot make the pictures larger.
    #[error("cannot make the pictures larger")]
    Enlargement(#[from] EnlargementError),
    /// The system refuses the thread that loads.
    #[error("cannot start loading")]
    NoLoader(#[source] io::Error),
    /// The thread that loads has stopped before its end.
    #[error("the loading has stopped before its end")]
    LoaderStopped(#[source] Stopped),
}
