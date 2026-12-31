use capsule_content::asset::AssetReference;
use capsule_model::skeleton::Attachment;

use super::ClipUses;

/// What the game adds to the file of a model to show it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelFigure {
    /// The file of the movements of its body.
    pub animations: Option<AssetReference>,
    /// What it does with these movements.
    pub clips: ClipUses,
    /// The parts its body holds.
    pub held: Vec<Attachment>,
    /// The parts that are shown, or nothing when they all are.
    pub shown_parts: Option<Vec<usize>>,
}

impl ModelFigure {
    /// Whether a part is shown.
    pub fn shows(&self, part: usize) -> bool {
        self.shown_parts
            .as_ref()
            .is_none_or(|parts| parts.contains(&part))
    }
}
