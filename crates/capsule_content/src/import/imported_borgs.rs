use std::collections::BTreeMap;

use super::borg_names::BorgNames;
use super::borg_source::BorgSource;
use super::{BorgKind, ImportError};
use crate::definition::borg::BorgDefinition;
use crate::definition::common::DefinitionId;

/// The borgs read from the disc.
#[derive(Debug, Default)]
pub(super) struct ImportedBorgs {
    /// Their definitions.
    pub(super) definitions: Vec<(DefinitionId, BorgDefinition)>,
    /// Their places in the tables.
    pub(super) kinds: BTreeMap<DefinitionId, BorgKind>,
    /// Names of the definitions.
    pub(super) names: BorgNames,
}

impl ImportedBorgs {
    /// Adds a borg.
    pub(super) fn add(&mut self, source: BorgSource, borg: BorgDefinition) -> Result<(), ImportError> {
        self.names.add(source)?;
        let id = source.id()?;
        self.kinds.insert(id.clone(), source.kind);
        self.definitions.push((id, borg));
        Ok(())
    }
}
