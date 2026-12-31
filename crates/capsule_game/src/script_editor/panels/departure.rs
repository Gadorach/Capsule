use capsule_content::layer::DefinitionKey;

/// Where the player goes from the scripts that are not saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Departure {
    /// Away from one script, which closes.
    Script(DefinitionKey),
    /// Out of the editor.
    Outside,
}
