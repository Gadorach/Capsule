use serde::{Deserialize, Serialize};

/// How ammunition comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reload {
    /// Everything at once, when nothing is left.
    WhenEmpty,
    /// One by one.
    OneByOne,
    /// Never.
    Never,
}
