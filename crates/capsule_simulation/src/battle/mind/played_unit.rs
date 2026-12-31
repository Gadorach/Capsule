use capsule_content::definition::common::DefinitionId;
use rhai::Dynamic;

use crate::battle::BattleUnit;
use crate::unit::UnitId;

/// The unit a mind plays.
#[derive(Debug, Clone)]
pub(in crate::battle) struct PlayedUnit<'a> {
    pub(super) id: UnitId,
    /// What it is for now.
    pub(super) borg: &'a DefinitionId,
    /// The borg as the scripts see it.
    pub(super) borg_value: Dynamic,
}

impl<'a> PlayedUnit<'a> {
    pub(in crate::battle) fn new(id: UnitId, unit: &'a BattleUnit) -> Self {
        Self {
            id,
            borg: &unit.profile().id,
            borg_value: unit.borg_value(),
        }
    }
}
