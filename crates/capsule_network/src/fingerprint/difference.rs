use serde::{Deserialize, Serialize};

use super::Label;

/// What two computers do not have in common.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Difference {
    /// The programs are not the same.
    Version,
    /// The discs are not the same.
    Disc {
        /// The disc of the other computer.
        theirs: Label,
    },
    /// The content is not the same.
    Content,
}
