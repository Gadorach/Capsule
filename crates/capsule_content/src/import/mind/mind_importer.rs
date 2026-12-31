use capsule_disc::executable::{Address, DolExecutable};
use toml::{Table, Value};

use super::{MindBindings, MindTables};
use crate::definition::TableDefinition;
use crate::definition::common::DefinitionId;
use crate::import::ImportError;
use crate::import::campaign::commander_id;
use crate::import::record::FieldKind;

/// What the times between two decisions are made of.
const WAIT: FieldKind = FieldKind::I16;

/// Reads the tables of the minds.
pub(in crate::import) struct MindImporter<'a> {
    pub(in crate::import) executable: &'a DolExecutable,
    pub(in crate::import) tables: &'a MindTables,
    pub(in crate::import) bindings: &'a MindBindings,
}

impl MindImporter<'_> {
    /// The tables, by name.
    pub(in crate::import) fn read(&self) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
        let table = |values| TableDefinition {
            rows: Vec::new(),
            values,
        };
        Ok(vec![
            (self.bindings.waits.clone(), table(self.waits()?)),
            (self.bindings.lists.clone(), table(self.lists()?)),
        ])
    }

    /// For each commander and each decision, the times of each level.
    fn waits(&self) -> Result<Table, ImportError> {
        (0..self.bindings.commander_count)
            .map(|commander| {
                let mut decisions = Table::new();
                for (decision, &table) in &self.tables.waits {
                    if let Some(levels) = self.executable.table_pointer(table, commander)? {
                        decisions.insert(decision.clone(), self.levels(levels)?);
                    }
                }
                Ok((commander_id(commander)?.to_string(), Value::Table(decisions)))
            })
            .collect()
    }

    fn levels(&self, table: Address) -> Result<Value, ImportError> {
        let draws = self.bindings.draw_count;
        let levels = (0..self.bindings.level_count).map(|level| {
            let row = table.offset(level * draws * WAIT.size());
            WAIT.read_all(self.executable, row, Some(draws))
        });
        Ok(Value::Array(levels.collect::<Result<_, _>>()?))
    }

    fn lists(&self) -> Result<Table, ImportError> {
        self.bindings
            .list_contents
            .iter()
            .filter_map(|(name, content)| Some((name, content, *self.tables.lists.get(name)?)))
            .map(|(name, content, address)| {
                let list = content
                    .kind
                    .read_all(self.executable, address, Some(content.count))?;
                Ok((name.clone(), list))
            })
            .collect()
    }
}
