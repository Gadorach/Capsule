use std::fmt;

use serde::{Deserialize, Serialize};

use super::AssetName;
use crate::definition::common::DefinitionId;

/// A file, or one file inside a container.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssetReference {
    /// The file or the container.
    pub file: AssetName,
    /// Position in the container, or nothing when the file is not a container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry: Option<usize>,
    /// What changes the colours of the model, or nothing to keep them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dye: Option<DefinitionId>,
}

impl AssetReference {
    /// A file that is not a container.
    #[must_use]
    pub const fn whole(file: AssetName) -> Self {
        Self {
            file,
            entry: None,
            dye: None,
        }
    }

    /// The file at a position in a container.
    #[must_use]
    pub const fn inside(file: AssetName, entry: usize) -> Self {
        Self {
            file,
            entry: Some(entry),
            dye: None,
        }
    }

    /// Whether another reference is to the same file, whatever its colours are.
    #[must_use]
    pub fn is_file_of(&self, other: &Self) -> bool {
        self.file == other.file && self.entry == other.entry
    }
}

impl fmt::Display for AssetReference {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.entry {
            Some(entry) => write!(formatter, "the file {entry} of `{}`", self.file),
            None => write!(formatter, "`{}`", self.file),
        }
    }
}
