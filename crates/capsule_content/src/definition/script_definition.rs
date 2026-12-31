use serde::{Deserialize, Serialize};

/// Functions several scripts share.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptDefinition {
    /// The functions.
    pub script: String,
}
