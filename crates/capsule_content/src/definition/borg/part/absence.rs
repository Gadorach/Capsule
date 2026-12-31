use serde::{Deserialize, Serialize};

/// How a definition writes that something is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Absence {
    /// The only way to write it.
    Nothing,
}
