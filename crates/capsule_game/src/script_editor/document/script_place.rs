use capsule_content::layer::DefinitionKey;

/// A place in a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptPlace {
    /// What it is the script of.
    pub key: DefinitionKey,
    /// The line then the letter, the first ones being 0, or nothing to stay where the player was.
    pub letter: Option<[usize; 2]>,
}
