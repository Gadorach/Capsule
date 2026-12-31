use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::statistics_record::StatisticsRecord;
use super::{BorgBindings, BorgKind, RegionTables};
use crate::definition::borg::{StrayLevels, StrayPlace};
use crate::definition::common::DefinitionId;

const HALFWORD_SIZE: u32 = 2;
/// Levels there are below the first one, the disc keeping a level in a byte with a sign.
const LEVELS_BELOW: u32 = i8::MIN.unsigned_abs() as u32;
/// Levels there are over it.
const LEVELS_ABOVE: u32 = i8::MAX as u32;

/// Reads what the borgs have at the levels that no battle gives them, from the lists of all the borgs.
pub(super) struct StrayLevelReader<'a> {
    pub(super) executable: &'a DolExecutable,
    pub(super) tables: &'a RegionTables,
    pub(super) bindings: &'a BorgBindings,
    /// Families of the disc, whose lists follow each other.
    pub(super) family_count: u32,
}

impl StrayLevelReader<'_> {
    /// What the borgs of these places in the tables have.
    pub(super) fn read(
        &self,
        borgs: &BTreeMap<DefinitionId, BorgKind>,
    ) -> Result<StrayLevels, DolExecutableError> {
        let families = (0..self.family_count)
            .map(|family| self.executable.table_pointer(self.tables.statistics, family));
        let families = families.collect::<Result<Vec<_>, _>>()?;
        let Some(first) = families.iter().flatten().min().copied() else {
            return Ok(StrayLevels::default());
        };
        let start = Address(first.0.saturating_sub(LEVELS_BELOW * StatisticsRecord::SIZE));
        let mut levels = StrayLevels::default();
        let mut last = LEVELS_BELOW;
        for (id, kind) in borgs {
            let Some(family) = families.get(kind.family as usize).copied().flatten() else {
                continue;
            };
            let record =
                (family.0 - start.0) / StatisticsRecord::SIZE + kind.variant * StatisticsRecord::PER_BORG;
            last = last.max(record);
            let place = StrayPlace {
                record: record as usize,
                experience: self.first_experience(*kind)? as usize,
            };
            levels.borgs.insert(id.clone(), place);
        }
        let mut last_colour = 0;
        for (index, colour) in (0..).zip(&self.bindings.colours) {
            let row = self.executable.u8(self.tables.colour_rows.offset(index))?;
            last_colour = last_colour.max(row.into());
            levels.colours.insert(colour.id.clone(), row.into());
        }
        for record in 0..=last + last_colour + LEVELS_ABOVE {
            let record = StatisticsRecord {
                executable: self.executable,
                address: start.offset(record * StatisticsRecord::SIZE),
            };
            levels.health.push(record.health()?.into());
            for (name, ammunition) in record.ammunition(&self.bindings.ammunition)? {
                levels.ammunition.entry(name).or_default().push(ammunition);
            }
        }
        // Over the last level, no experience gives another one.
        let last = levels.borgs.values().map(|place| place.experience).max();
        let last = last.map_or(0, |last| last as u32) + self.bindings.levels - 1;
        let start = Address(
            self.tables
                .growth_levels
                .0
                .saturating_sub(LEVELS_BELOW * HALFWORD_SIZE),
        );
        let experience = (0..last).map(|place| self.executable.i16(start.offset(place * HALFWORD_SIZE)));
        levels.experience = experience
            .map(|asked| asked.map(i32::from))
            .collect::<Result<_, _>>()?;
        Ok(levels)
    }

    /// Where the experience of a borg starts in the list.
    fn first_experience(&self, kind: BorgKind) -> Result<u32, DolExecutableError> {
        let growths = self.executable.table_pointer(self.tables.growths, kind.family)?;
        let growth = growths.map(|growths| self.executable.u8(growths.offset(kind.variant)));
        let growth = growth.transpose()?.map_or(0, u32::from);
        Ok(LEVELS_BELOW + growth * (self.bindings.levels - 1))
    }
}
