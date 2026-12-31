use capsule_disc::executable::{Address, DolExecutable};
use toml::Table;

use super::identifiers::borg_id;
use crate::definition::TableDefinition;
use crate::import::ImportError;

const NUMBER_SIZE: u32 = 2;
/// Number of borgs a family can have at most.
const FAMILY_SIZE: u32 = 0x100;

/// Field that receives the first form of the borg of a row.
const BORG: &str = "borg";

/// Reads the list the player knows the borgs by, whose rows can stand for several forms of a borg.
pub(super) struct ListReader<'a> {
    pub(super) executable: &'a DolExecutable,
    /// Position of each borg in the list, by family.
    pub(super) places: Address,
    /// Number of borgs in each family.
    pub(super) variant_counts: Address,
    pub(super) family_count: u32,
}

impl ListReader<'_> {
    /// The list as a table: a row for each number, and the number of each borg, from 1.
    pub(super) fn read(&self) -> Result<TableDefinition, ImportError> {
        let mut table = TableDefinition::default();
        for family in 0..self.family_count {
            let Some(places) = self.executable.table_pointer(self.places, family)? else {
                continue;
            };
            let count = self.executable.u8(self.variant_counts.offset(family))?;
            for variant in 0..u32::from(count) {
                let place = self.executable.i16(places.offset(variant * NUMBER_SIZE))?;
                let Ok(place) = usize::try_from(place) else {
                    continue;
                };
                self.add(&mut table, family * FAMILY_SIZE + variant, place)?;
            }
        }
        Ok(table)
    }

    fn add(&self, table: &mut TableDefinition, borg: u32, place: usize) -> Result<(), ImportError> {
        let borg = borg_id(borg as u16)?.to_string();
        if table.rows.len() <= place {
            table.rows.resize_with(place + 1, Table::new);
        }
        let row = &mut table.rows[place];
        if !row.contains_key(BORG) {
            row.insert(BORG.to_owned(), borg.clone().into());
        }
        table.values.insert(borg, (place as i64 + 1).into());
        Ok(())
    }
}
