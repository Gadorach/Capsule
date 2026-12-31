use std::collections::BTreeMap;

use serde::Deserialize;

use crate::definition::common::DefinitionId;

/// How the number the disc puts in a slot becomes an action.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionBinding {
    /// Slot of the table of the borg.
    pub slot: u32,
    /// Action for each number.
    pub by_number: BTreeMap<String, DefinitionId>,
    /// Action for the other numbers, or nothing when the borg cannot do it.
    #[serde(default)]
    pub otherwise: Option<DefinitionId>,
}
