use std::fmt;

use serde::{Deserialize, Serialize};

use crate::animation::ClipKey;

/// Where a movement comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MovementOwner {
    /// The file of the model, which keeps it for one of its parts.
    Part {
        /// The part.
        part: usize,
        /// Its position among the movements of the part.
        index: usize,
    },
    /// The file of the movements of the body.
    Body(ClipKey),
}

impl MovementOwner {
    /// The part it moves.
    #[must_use]
    pub const fn part(&self) -> usize {
        match *self {
            Self::Part { part, .. } => part,
            Self::Body(_) => 0,
        }
    }
}

impl fmt::Display for MovementOwner {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Part { part, index } => write!(formatter, "{index} of the part {part}"),
            Self::Body(key) => write!(formatter, "{}:{} of the body", key.group, key.index),
        }
    }
}
