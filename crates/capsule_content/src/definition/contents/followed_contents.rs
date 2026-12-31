use serde::{Deserialize, Serialize};

/// A part of the contents of a screen that only counts when its script makes something of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowedContents {
    /// What the player can choose.
    Choices,
    /// The music.
    Music,
    /// What going back does.
    Back,
}
