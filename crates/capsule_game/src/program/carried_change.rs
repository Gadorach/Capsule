use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::modification::CarriedModification;

/// Other mods that are only in memory.
#[derive(Debug)]
pub(super) struct CarriedChange {
    /// The mods.
    pub(super) carried: Vec<Arc<CarriedModification>>,
    /// The screen the player goes on with.
    pub(super) screen: DefinitionId,
    /// How it was when the content started to be read.
    pub(super) stay: String,
}
