use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};
use serde::Deserialize;

use super::RulesBindings;
use crate::definition::condition::{ConditionLevels, SizeLevel};

const NUMBER_SIZE: u32 = 4;
const SIZE_LEVEL_SIZE: u32 = 0x0c;
const TEMPO: u32 = 0x04;
const STRIDE: u32 = 0x08;

/// Addresses of what the levels of some conditions change.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LevelTables {
    /// Tempos of the slowed units.
    pub slow: Address,
    /// Tempos of the hastened units.
    pub fast: Address,
    /// The scales of sizes.
    pub sizes: Vec<Address>,
}

impl LevelTables {
    /// Reads every level.
    pub(super) fn read(
        &self,
        executable: &DolExecutable,
        bindings: &RulesBindings,
    ) -> Result<ConditionLevels, DolExecutableError> {
        let tempos = |table: Address| {
            (0..bindings.tempo_levels)
                .map(|level| executable.f32(table.offset(level * NUMBER_SIZE)))
                .collect::<Result<_, _>>()
        };
        let sizes = |table: &Address| {
            (0..bindings.size_levels)
                .map(|level| {
                    let record = table.offset(level * SIZE_LEVEL_SIZE);
                    Ok(SizeLevel {
                        scale: executable.f32(record)?,
                        tempo: executable.f32(record.offset(TEMPO))?,
                        stride: executable.f32(record.offset(STRIDE))?,
                    })
                })
                .collect::<Result<_, DolExecutableError>>()
        };
        Ok(ConditionLevels {
            slow: tempos(self.slow)?,
            fast: tempos(self.fast)?,
            sizes: self.sizes.iter().map(sizes).collect::<Result<_, _>>()?,
            usual_size: bindings.usual_size,
        })
    }
}
