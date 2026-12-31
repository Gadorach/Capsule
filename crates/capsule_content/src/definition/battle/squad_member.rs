use serde::{Deserialize, Serialize};

use crate::definition::common::DefinitionId;

/// A borg of a squad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SquadMember {
    /// The borg.
    pub borg: DefinitionId,
    /// Its colour, or nothing for the usual one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<String>,
    /// Its level, or nothing for the one of its commander.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i32>,
    /// Hit points it comes with, or nothing for all of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<u32>,
}
