use serde::{Deserialize, Serialize};

use super::MarkSign;

/// What a whole number of a sequence must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MarkValue {
    /// Any number of that sign.
    Sign(MarkSign),
    /// That number.
    Exactly(i32),
}
