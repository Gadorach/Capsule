use serde::{Deserialize, Serialize};
use toml::Table;

use super::FormField;

/// What a table can be, which one of its fields tells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormSorts {
    /// The field that tells it.
    pub field: String,
    /// What it can be, in the order of the choice.
    pub each: Vec<FormSort>,
}

/// One of the things that a table can be.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormSort {
    /// What the field tells.
    pub value: String,
    /// The text of the editor that names it, the value being the name of this text when nothing is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The other fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FormField>,
    /// What they have in a new table.
    #[serde(default, skip_serializing_if = "Table::is_empty")]
    pub new: Table,
}
