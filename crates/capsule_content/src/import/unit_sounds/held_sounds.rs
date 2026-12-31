use capsule_disc::executable::DolExecutable;
use serde::Deserialize;

use super::UnitSoundTables;
use crate::definition::audio::{HeldSound, SoundName};
use crate::definition::common::DefinitionId;
use crate::definition::{DefinitionKind, TableDefinition};
use crate::import::ImportError;
use crate::layer::DefinitionKey;

const RECORD_START: u32 = 0;
const RECORD_END: u32 = 2;
const RECORD_NEAR: u32 = 4;
const RECORD_LASTS: u32 = 8;

/// Table that receives the sounds the units hold.
const HELD_SOUNDS: &str = "held_sounds";

/// What the disc does not say of a sound a unit holds.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeldSoundBinding {
    /// Name it is asked by.
    pub name: String,
    /// Place among the sounds a unit holds.
    pub place: u32,
}

/// The sounds the units hold, as the rows of a table.
pub(in crate::import) fn read_held_sounds(
    executable: &DolExecutable,
    tables: &UnitSoundTables,
    bindings: &[HeldSoundBinding],
) -> Result<Vec<(DefinitionId, TableDefinition)>, ImportError> {
    let id: DefinitionId = HELD_SOUNDS.parse()?;
    let mut rows = Vec::new();
    for (index, binding) in (0..).zip(bindings) {
        let Some(record) = executable.table_pointer(tables.held, index)? else {
            continue;
        };
        let sound = |field| {
            let number = executable.i16(record.offset(field))?;
            Ok::<_, ImportError>(SoundName::Number(number.into()))
        };
        let held = HeldSound {
            name: binding.name.clone(),
            start: sound(RECORD_START)?,
            end: sound(RECORD_END)?,
            is_near: executable.i16(record.offset(RECORD_NEAR))? != 0,
            lasts: executable.u32(record.offset(RECORD_LASTS))?,
            place: binding.place,
        };
        let row = toml::Table::try_from(held).map_err(|source| ImportError::Unwritable {
            key: DefinitionKey {
                kind: DefinitionKind::Table,
                id: id.clone(),
            },
            source,
        })?;
        rows.push(row);
    }
    let table = TableDefinition {
        rows,
        values: toml::Table::new(),
    };
    Ok(vec![(id, table)])
}
