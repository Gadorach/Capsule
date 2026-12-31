use std::collections::BTreeMap;

use capsule_disc::bytes::ByteView;
use capsule_disc::executable::{Address, DolExecutable};

use super::ImportError;
use crate::definition::borg::combat::WeaponDefinition;
use crate::definition::common::DefinitionId;

const WORD_SIZE: usize = 4;
/// Mark of the slots without anything.
const NOTHING: u8 = 0xff;
/// Kind of the attacks that have an entry for each thing the unit does, its landing included.
const OWN_LANDING: u8 = 0;

const BODY_STANCE: u32 = 0x01;
const BODY_ATTACKS: u32 = 0xb8;
const BODY_CHARGES: u32 = 0xbb;
/// Position of what each weapon has to gather, in the statistics file.
const CHARGE_MAXIMUMS: usize = 0x184;

/// Slot of the special weapon.
const SPECIAL_SLOT: u32 = 2;
/// Stances of the borgs whose special weapon can be an action of its own.
const ACTING_STANCES: [u8; 2] = [2, 5];
/// Position of that action in the table of the actions.
const SPECIAL_ACTION: u32 = 0x41;

/// What the weapons of a borg are read from.
pub(super) struct WeaponTable<'a> {
    pub(super) executable: &'a DolExecutable,
    /// Table of the family.
    pub(super) body: Address,
    /// Statistics file.
    pub(super) statistics: &'a [u8],
    /// Table of the actions, if the borg has one.
    pub(super) actions: Option<Address>,
}

impl WeaponTable<'_> {
    /// The weapons, `slots` giving their places in the tables.
    pub(super) fn read(
        &self,
        borg: &DefinitionId,
        slots: &BTreeMap<String, u32>,
    ) -> Result<BTreeMap<String, WeaponDefinition>, ImportError> {
        let slots = slots.iter();
        slots
            .map(|(name, &slot)| {
                let weapon = WeaponDefinition {
                    is_usable: self.is_usable(slot)?,
                    cuts_landing: self.executable.u8(self.body.offset(BODY_ATTACKS + slot))? == OWN_LANDING,
                    charge: self.charge(borg, slot)?,
                };
                Ok((name.clone(), weapon))
            })
            .collect()
    }

    fn is_usable(&self, slot: u32) -> Result<bool, ImportError> {
        if self.executable.u8(self.body.offset(BODY_ATTACKS + slot))? != NOTHING {
            return Ok(true);
        }
        let stance = self.executable.u8(self.body.offset(BODY_STANCE))?;
        match self.actions {
            Some(actions) if slot == SPECIAL_SLOT && ACTING_STANCES.contains(&stance) => {
                Ok(self.executable.u8(actions.offset(SPECIAL_ACTION))? != NOTHING)
            }
            _ => Ok(false),
        }
    }

    fn charge(&self, borg: &DefinitionId, slot: u32) -> Result<Option<f32>, ImportError> {
        if self.executable.u8(self.body.offset(BODY_CHARGES + slot))? == NOTHING {
            return Ok(None);
        }
        let maximum = ByteView::new(self.statistics).f32(CHARGE_MAXIMUMS + slot as usize * WORD_SIZE);
        maximum.map(Some).map_err(|source| ImportError::ShortStatistics {
            borg: borg.clone(),
            source,
        })
    }
}
