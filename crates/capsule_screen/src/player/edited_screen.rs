use capsule_content::definition::common::DefinitionId;

/// What replaces the script of a screen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditedScreen {
    /// Its script, or nothing to keep the one it has.
    pub script: Option<String>,
    /// The shared scripts it uses, or nothing to keep those it has.
    pub uses: Option<Vec<DefinitionId>>,
}
