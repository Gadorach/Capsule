use std::sync::Arc;

use capsule_screen::player::EditedScripts;

use super::kept_activity::KeptActivity;

/// What the game goes back to once the scripts that are tried are given up.
#[derive(Debug)]
pub(super) struct TrialStart {
    /// What was there.
    pub(super) kept: KeptActivity,
    /// The scripts that were used.
    pub(super) edited: Arc<EditedScripts>,
}
