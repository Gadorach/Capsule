use std::sync::Arc;

use capsule_content::definition::common::DefinitionId;
use capsule_content::library::ContentLibrary;

use super::FirstActivity;

/// A game that is played for a while with a content that is not written.
#[derive(Debug, Clone)]
pub struct ContentTrial {
    /// The content.
    pub library: Arc<ContentLibrary>,
    /// What the player does first.
    pub first: FirstActivity,
    /// The screens that end the trial instead of being shown.
    pub ends_at: Vec<DefinitionId>,
}
