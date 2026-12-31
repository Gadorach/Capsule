use capsule_content::definition::common::DefinitionId;

/// A borg a screen shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorgOnShow {
    /// The borg.
    pub borg: DefinitionId,
    /// Its colour.
    pub colour: String,
    /// The clip or the sequence it plays first.
    pub movement: String,
    /// The borg whose clips and sequences it plays, when they are not its own.
    pub movement_of: Option<DefinitionId>,
    /// The rules of the battles it acts as in.
    pub rules: DefinitionId,
}
