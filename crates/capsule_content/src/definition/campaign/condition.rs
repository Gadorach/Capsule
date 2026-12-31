use serde::{Deserialize, Serialize};

/// Something the campaign can check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    /// Name of what is checked, which the scripts of the campaign know.
    pub test: String,
    /// What the check needs.
    #[serde(flatten)]
    pub values: toml::Table,
}
