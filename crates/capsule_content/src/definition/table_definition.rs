use serde::{Deserialize, Serialize};

/// Values only the scripts understand.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TableDefinition {
    /// The records, in order.
    #[serde(default)]
    pub rows: Vec<toml::Table>,
    /// Other values.
    #[serde(flatten)]
    pub values: toml::Table,
}
