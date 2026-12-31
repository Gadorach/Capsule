use std::path::PathBuf;
use std::sync::Arc;

use capsule_content::modification::CarriedModification;

use crate::settings::PlayerSettings;

/// What a game is made of.
#[derive(Debug, Clone)]
pub struct SessionSource {
    /// The image of a disc.
    pub disc: PathBuf,
    /// What the player has chosen before.
    pub settings: PlayerSettings,
    /// The mods that are only in memory, in the order they are loaded.
    pub carried: Vec<Arc<CarriedModification>>,
}
