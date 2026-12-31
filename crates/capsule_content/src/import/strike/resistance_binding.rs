use serde::Deserialize;

use super::FlagWord;

/// A flag of what the borgs withstand that is not a condition.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistanceBinding {
    /// Name of what they withstand.
    pub name: String,
    /// Where the flag is.
    pub word: FlagWord,
    /// The flag.
    pub flag: u16,
}
