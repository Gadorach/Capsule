use serde::{Deserialize, Serialize};
use toml::Table;

use crate::definition::common::DefinitionId;

/// What shows a definition beside its fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormPreview {
    /// The screen that shows the definition.
    pub screen: DefinitionId,
    /// What this screen is given, with the same marks as what tries the definition.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub arguments: Table,
    /// Whether there is nothing to see, but only something to hear.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_only_heard: bool,
    /// The parts the player chooses between, the first one being shown until then.
    ///
    /// The part that has the name of a field is shown when this field changes.
    /// What is only heard has fields there, and what each of them has under a name is heard by itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<String>,
}
