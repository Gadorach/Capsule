use capsule_content::definition::common::DefinitionId;
use capsule_simulation::battle::FirstBorg;
use serde::Serialize;

/// A borg in one of its colours.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BorgReport {
    /// The borg.
    pub borg: DefinitionId,
    /// Its colour.
    pub colour: String,
}

impl From<&FirstBorg> for BorgReport {
    fn from(first: &FirstBorg) -> Self {
        Self {
            borg: first.borg.clone(),
            colour: first.colour.clone(),
        }
    }
}
