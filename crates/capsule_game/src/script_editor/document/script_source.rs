use capsule_content::definition::common::DefinitionId;

/// What a script is without the mod that receives the changes, and what this mod makes of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptSource {
    /// Its text without the mod, or nothing when only the mod has it.
    pub original: Option<String>,
    /// Name of the other mod this text comes from, or nothing when it is the one of the game.
    pub owner: Option<String>,
    /// The shared scripts its screen uses without the mod.
    pub uses: Vec<DefinitionId>,
    /// Its text in the mod, if it is there.
    pub written: Option<String>,
    /// The shared scripts its screen uses besides the others because of the mod.
    pub added: Vec<DefinitionId>,
}

impl ScriptSource {
    /// Its text as the files are.
    pub fn text(&self) -> &str {
        let text = self.written.as_ref().or(self.original.as_ref());
        text.map_or("", String::as_str)
    }
}
