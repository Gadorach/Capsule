use capsule_content::definition::common::DefinitionId;

/// Who gives a function.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum FunctionOrigin {
    /// The script that calls it.
    Own,
    /// A script the other ones share.
    Shared(DefinitionId),
    /// The game.
    Game,
    /// The language.
    Language,
}
