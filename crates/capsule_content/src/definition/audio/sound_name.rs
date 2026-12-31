use std::fmt;

use serde::{Deserialize, Serialize};

/// Which sound, piece of music, speaker or clip is meant.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SoundName {
    /// Its number in the game.
    Number(i64),
    /// The identifier of its definition.
    Named(String),
}

impl fmt::Display for SoundName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Number(number) => number.fmt(formatter),
            Self::Named(name) => name.fmt(formatter),
        }
    }
}
