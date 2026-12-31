use serde::{Deserialize, Serialize};

use super::ConditionStacking;
use crate::definition::action::Assignments;
use crate::definition::common::DefinitionId;

/// Expression of what is always so.
const ALWAYS: &str = "true";

/// Something that lasts on a unit, such as what slows it.
///
/// The expressions find the level and the ticks left in `unit.conditions`, by the name of the condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionDefinition {
    /// Ticks it lasts, the one the unit receives it in included.
    pub ticks: u32,
    /// Ticks it lasts at least when the unit receives it again, all of its ticks without any number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renewed_ticks: Option<u32>,
    /// Expression that is true when a unit receives it.
    #[serde(default = "always")]
    pub when: String,
    /// Expression that is true in the ticks its time passes in.
    #[serde(default = "always")]
    pub passes: String,
    /// What becomes of its level when the unit receives it again.
    #[serde(default)]
    pub stacking: ConditionStacking,
    /// Whether it goes on when the unit turns into another borg.
    #[serde(default)]
    pub outlives_forms: bool,
    /// Borgs it can turn a unit into, which are loaded with everything that gives it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<DefinitionId>,
    /// What changes for a unit that receives it and does not have it yet.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub start: Assignments,
    /// What changes for the unit at every tick of the battle, however slow it is.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub tick: Assignments,
    /// What changes for the unit when it no longer has it.
    #[serde(default, skip_serializing_if = "Assignments::is_empty")]
    pub end: Assignments,
}

fn always() -> String {
    ALWAYS.to_owned()
}
