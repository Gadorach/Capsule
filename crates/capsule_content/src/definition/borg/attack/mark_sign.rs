use serde::{Deserialize, Serialize};

/// What a number of a sequence must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkSign {
    /// Anything but zero.
    Any,
    /// Above zero.
    Positive,
    /// Under zero.
    Negative,
}
