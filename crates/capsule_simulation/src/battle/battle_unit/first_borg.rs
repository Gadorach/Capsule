use capsule_content::definition::common::DefinitionId;

use crate::battle::UnitSpawn;

/// What the defeat of a unit counts as: the borg that has arrived, whatever it has turned into since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstBorg {
    /// The borg, or the one it is a form of when it has arrived as what that one turns into.
    pub borg: DefinitionId,
    /// Its colour.
    pub colour: String,
}

impl FirstBorg {
    /// The borg of a unit that arrives.
    pub(super) fn new(spawn: &UnitSpawn) -> Self {
        Self {
            borg: spawn.profile.base_id().clone(),
            colour: spawn.colour.clone(),
        }
    }
}
