use serde::{Deserialize, Serialize};

/// When a joint turns on itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwirlMoment {
    /// During the whole stage.
    Always,
    /// While the first number of the sequence is positive.
    Marked,
    /// While the second number of the sequence sets its pace.
    Linked,
}
