use serde::{Deserialize, Serialize};

use crate::definition::common::{DefinitionId, LocalisedText};

/// Someone who leads borgs.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CommanderDefinition {
    /// Name shown to the player.
    #[serde(default)]
    pub name: LocalisedText,
    /// The borgs this person leads, from the first moments of the campaign to the last ones.
    #[serde(default)]
    pub squads: Vec<Vec<DefinitionId>>,
    /// The number that the missions and the saves of the disc have for this person, those of a mod having none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<i64>,
    /// The one whose pictures and voice stand for those that this person does not have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub like: Option<DefinitionId>,
    /// Free values the scripts can read.
    #[serde(flatten)]
    pub values: toml::Table,
}
