use serde::{Deserialize, Serialize};

use crate::fingerprint::Label;

/// What a player does, whether they play with others or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occupation {
    /// The name the content gives to it, which each computer puts into words.
    pub activity: Label,
    /// Whether the player waits for the others of the party to play.
    pub is_ready: bool,
}
