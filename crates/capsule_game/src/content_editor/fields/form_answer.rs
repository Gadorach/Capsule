use capsule_authoring::bench::BenchChange;
use capsule_content::place::FieldPlace;

use crate::content_editor::ContentQuestion;
use crate::content_editor::preview::HeardItem;
use crate::model_editor::ModelPlace;

/// What the player asks of the fields.
#[derive(Debug, Default)]
pub struct FormAnswer {
    /// What changes.
    pub changes: Vec<BenchChange>,
    /// What the player wants to see beside the fields.
    pub watched: Option<FieldPlace>,
    /// What the player wants to hear, or not to hear any more.
    pub heard: Option<HeardItem>,
    /// The file that the player wants to bring.
    pub asked: Option<ContentQuestion>,
    /// What the player wants to change in a model.
    pub model: Option<ModelPlace>,
}

impl FormAnswer {
    /// Adds a change.
    pub fn push(&mut self, change: BenchChange) {
        self.changes.push(change);
    }
}
