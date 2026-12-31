use serde::{Deserialize, Serialize};

use super::action::Assignments;

/// Something a borg does all the time besides its actions, such as putting its weapons away.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RoutineDefinition {
    /// What changes for a unit that gets the borg.
    #[serde(skip_serializing_if = "Assignments::is_empty")]
    pub start: Assignments,
    /// What changes at every tick, once the unit has moved and its clips have gone on.
    #[serde(skip_serializing_if = "Assignments::is_empty")]
    pub tick: Assignments,
}
