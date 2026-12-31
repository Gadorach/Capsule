use std::collections::BTreeSet;

use capsule_content::definition::common::DefinitionId;
use capsule_content::definition::contents::{FollowedContents, ScreenPreview};

/// A screen of the game, as the lists of the editor show it.
#[derive(Debug, Clone, PartialEq)]
pub struct KnownScreen {
    /// The screen.
    pub id: DefinitionId,
    /// What the player reads.
    pub label: String,
    /// How it is opened alone.
    pub preview: ScreenPreview,
    /// What its script makes something of.
    pub follows: BTreeSet<FollowedContents>,
}
