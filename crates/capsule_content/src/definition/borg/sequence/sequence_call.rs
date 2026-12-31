use serde::{Deserialize, Serialize};

/// Something a sequence asks its borg for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SequenceCall {
    /// Number of what it asks for.
    pub number: u32,
    /// Number that goes with it.
    pub value: u32,
}
