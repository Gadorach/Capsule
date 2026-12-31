use capsule_disc::executable::{Address, DolExecutable};
use toml::{Table, Value};

use super::identifiers::borg_id;
use crate::definition::TableDefinition;
use crate::import::ImportError;

const RECIPE_SIZE: u32 = 0x10;
const RECIPE_BORG: u32 = 0x00;
const RECIPE_PARTS: u32 = 0x02;
const RECIPE_POINTS: u32 = 0x04;
/// Number of colours a borg has in the campaign.
const COLOUR_COUNT: u32 = 6;
const NUMBER_SIZE: u32 = 2;

/// Field that receives the number of parts, 1 when the borg comes whole.
const PARTS: &str = "parts";
/// Field that receives the points to gather against each colour, a negative number when it never comes.
const POINTS: &str = "points";
/// Field that receives the number of the borg in the list of the player, from 1.
const NUMBER: &str = "number";

/// Reads what each borg the player gathers is made from.
pub(super) struct RecipeReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) recipes: Address,
    /// Position of each borg in the list of the player, by family.
    pub(super) borg_places: Address,
}

impl RecipeReader<'_> {
    /// The recipes as a table that names their borgs.
    pub(super) fn read(&self) -> Result<TableDefinition, ImportError> {
        let mut table = TableDefinition::default();
        for position in 0.. {
            let record = self.recipes.offset(position * RECIPE_SIZE);
            let number = self.executable.i16(record.offset(RECIPE_BORG))?;
            let Ok(borg) = u16::try_from(number) else {
                break;
            };
            let recipe = self.recipe(record, borg)?;
            table
                .values
                .insert(borg_id(borg)?.to_string(), Value::Table(recipe));
        }
        Ok(table)
    }

    fn recipe(&self, record: Address, borg: u16) -> Result<Table, ImportError> {
        let points = (0..COLOUR_COUNT).map(|colour| {
            let address = record.offset(RECIPE_POINTS + colour * NUMBER_SIZE);
            Ok(Value::from(i64::from(self.executable.i16(address)?)))
        });
        let points = points.collect::<Result<_, ImportError>>()?;
        let parts = self.executable.i16(record.offset(RECIPE_PARTS))?;
        let mut recipe = Table::from_iter([
            (PARTS.to_owned(), i64::from(parts).into()),
            (POINTS.to_owned(), Value::Array(points)),
        ]);
        let [family, variant] = borg.to_be_bytes().map(u32::from);
        if let Some(places) = self.executable.table_pointer(self.borg_places, family)? {
            let place = self.executable.i16(places.offset(variant * NUMBER_SIZE))?;
            recipe.insert(NUMBER.to_owned(), (i64::from(place) + 1).into());
        }
        Ok(recipe)
    }
}
