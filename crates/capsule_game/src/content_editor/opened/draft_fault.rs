use capsule_content::layer::DefinitionKey;
use capsule_content::place::FieldPlace;

/// What is wrong with the definitions of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftFault {
    /// A definition has a missing, unknown or wrong field, whose place is told when it is known.
    Field(Option<FieldPlace>),
    /// A definition refers to one that does not exist.
    Target(DefinitionKey),
    /// A definition the game needs is missing.
    Missing,
    /// Something else, which only the error tells.
    Other,
}
