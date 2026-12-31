use capsule_content::layer::DefinitionKey;

use super::{AssignmentSubject, ScriptPlace};

/// Where assignments are written.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AssignmentSource<'a> {
    /// The definition.
    pub(crate) definition: &'a DefinitionKey,
    /// Path of the table in the definition.
    pub(crate) part: &'a str,
    /// What they change.
    pub(crate) subject: AssignmentSubject,
}

impl AssignmentSource<'_> {
    /// Where something of the part is written.
    pub(crate) fn place(&self, target: &str) -> ScriptPlace {
        ScriptPlace {
            definition: self.definition.clone(),
            field: format!("{}.{target}", self.part),
        }
    }
}
