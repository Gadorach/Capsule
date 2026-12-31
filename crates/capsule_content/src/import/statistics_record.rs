use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::borg::combat::{AmmunitionDefinition, Reload};

const AMMUNITION: u32 = 0x02;
const AMMUNITION_SIZE: u32 = 0x08;
const AMMUNITION_MAXIMUM: u32 = 0x02;
const AMMUNITION_RELOAD: u32 = 0x04;
const AMMUNITION_RELOAD_TICKS: u32 = 0x06;
const RELOADS_WHEN_EMPTY: u16 = 0;
const RELOADS_ONE_BY_ONE: u16 = 1;

/// What a borg has at a level in a colour.
#[derive(Debug, Clone, Copy)]
pub(super) struct StatisticsRecord<'a> {
    pub(super) executable: &'a DolExecutable,
    /// Where it is.
    pub(super) address: Address,
}

impl StatisticsRecord<'_> {
    pub(super) const SIZE: u32 = 0x12;
    /// Records of each borg.
    pub(super) const PER_BORG: u32 = 20;

    /// Hit points.
    pub(super) fn health(self) -> Result<i16, DolExecutableError> {
        self.executable.i16(self.address)
    }

    /// The ammunition whose places are `slots`, by name.
    pub(super) fn ammunition(
        self,
        slots: &BTreeMap<String, u32>,
    ) -> Result<BTreeMap<String, AmmunitionDefinition>, DolExecutableError> {
        slots
            .iter()
            .map(|(name, slot)| {
                let ammunition = self.address.offset(AMMUNITION + slot * AMMUNITION_SIZE);
                let field = |field: u32| self.executable.u16(ammunition.offset(field));
                let ammunition = AmmunitionDefinition {
                    initial: field(0)?.into(),
                    maximum: field(AMMUNITION_MAXIMUM)?.into(),
                    reload: match field(AMMUNITION_RELOAD)? {
                        RELOADS_WHEN_EMPTY => Reload::WhenEmpty,
                        RELOADS_ONE_BY_ONE => Reload::OneByOne,
                        _ => Reload::Never,
                    },
                    reload_ticks: field(AMMUNITION_RELOAD_TICKS)?.into(),
                };
                Ok((name.clone(), ammunition))
            })
            .collect()
    }
}
