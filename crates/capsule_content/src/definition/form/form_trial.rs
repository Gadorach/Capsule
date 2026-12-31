use serde::{Deserialize, Serialize};
use toml::Table;

use crate::definition::common::DefinitionId;

/// What tries a definition without leaving the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormTrial {
    /// The screen that shows the definition.
    pub screen: DefinitionId,
    /// What this screen is given.
    ///
    /// `{id}` stands for the name of the definition, `{part}` for the part the player looks at and `{item}` for the
    /// position of an item of this part.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub arguments: Table,
    /// The screens that end the trial instead of being shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ends_at: Vec<DefinitionId>,
}
