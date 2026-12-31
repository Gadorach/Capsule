use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::common::DefinitionId;

/// How the machine plays a unit: a script that uses the controls a player would use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MindDefinition {
    /// Functions it shares with other scripts.
    #[serde(default)]
    pub uses: Vec<DefinitionId>,
    /// Tables the script reads, by the name it gives them.
    #[serde(default)]
    pub tables: BTreeMap<String, DefinitionId>,
    /// Values the script reads.
    #[serde(default)]
    pub values: toml::Table,
    /// The script, stored next to the definition.
    pub script: String,
}
