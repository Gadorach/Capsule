use capsule_content::layer::DefinitionKey;

use crate::script_editor::document::ScriptOwner;

/// A script that can be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptEntry {
    /// What it is the script of.
    pub key: DefinitionKey,
    /// Who gives its text.
    pub owner: ScriptOwner,
}
