use serde::Deserialize;

/// The lists of a table that belong to the borgs of a family, one after the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FamilyLists {
    /// The family.
    pub family: u32,
    /// Position of the list of its first borg.
    pub first: u32,
}
