use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{FusionResult, MeetingPlace};
use crate::definition::common::DefinitionId;

/// The borgs a borg becomes one with, when both ask for the burst of their team together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FusionDefinition {
    /// Whether this borg moves the one they become, unless only the other one has a player.
    #[serde(default)]
    pub leads: bool,
    /// Where it goes to meet the other one.
    #[serde(default)]
    pub place: MeetingPlace,
    /// What they become, by the other borg.
    pub with: BTreeMap<DefinitionId, FusionResult>,
}
