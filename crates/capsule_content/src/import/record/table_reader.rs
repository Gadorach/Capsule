use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable};

use super::TableBinding;
use crate::definition::TableDefinition;
use crate::definition::common::DefinitionId;
use crate::import::ImportError;

/// Reads the tables only the scripts understand.
pub(crate) struct TableReader<'a> {
    pub(crate) executable: &'a DolExecutable,
    /// What the tables are made of.
    pub(crate) bindings: &'a BTreeMap<DefinitionId, TableBinding>,
    /// Where they are, by name.
    pub(crate) addresses: &'a BTreeMap<String, Address>,
}

impl TableReader<'_> {
    /// Every table, leaving out those the disc has not.
    pub(crate) fn read(&self) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let mut tables = Vec::new();
        for (id, binding) in self.bindings {
            let Some(address) = self.addresses.get(id.as_str()) else {
                continue;
            };
            let rows = (0..binding.count)
                .map(|row| {
                    binding
                        .fields
                        .read(self.executable, address.offset(row * binding.size))
                })
                .collect::<Result<_, _>>()?;
            let table = TableDefinition {
                rows,
                values: toml::Table::new(),
            };
            tables.push((id.clone(), table));
        }
        Ok(tables)
    }
}
