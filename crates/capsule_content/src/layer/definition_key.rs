use std::fmt;
use std::path::{Path, PathBuf};

use super::layer_tables::{DEFINITION_EXTENSION, SCRIPT_EXTENSION};
use crate::definition::DefinitionKind;
use crate::definition::common::DefinitionId;

/// What identifies a definition among all of them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DefinitionKey {
    /// Family of the definition.
    pub kind: DefinitionKind,
    /// Its name in the family.
    pub id: DefinitionId,
}

impl DefinitionKey {
    /// The file that describes it in a folder of definitions.
    #[must_use]
    pub fn file(&self, folder: &Path) -> PathBuf {
        self.file_with(folder, DEFINITION_EXTENSION)
    }

    /// The file of its script in a folder of definitions.
    #[must_use]
    pub fn script(&self, folder: &Path) -> PathBuf {
        self.file_with(folder, SCRIPT_EXTENSION)
    }

    fn file_with(&self, folder: &Path, extension: &str) -> PathBuf {
        folder
            .join(self.kind.folder())
            .join(format!("{}.{extension}", self.id))
    }
}

impl fmt::Display for DefinitionKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.kind, self.id)
    }
}
