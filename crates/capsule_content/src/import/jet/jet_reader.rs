use std::collections::BTreeMap;

use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::{JetBindings, JetTables};
use crate::asset::PictureReference;
use crate::definition::jet::{JetDefinition, JetFlame};
use crate::import::borg_setup::BorgSetup;
use crate::import::borg_statistics::DEGREES_PER_UNIT;

const JET_SIZE: u32 = 8;
const JET_FLAME_COUNT: u32 = 0;
const JET_NUMBER: u32 = 2;
const JET_FLAMES: u32 = 4;

const FLAME_SIZE: u32 = 0x18;
const FLAME_PIECE: u32 = 0;
const FLAME_JOINT: u32 = 1;
const FLAME_BEND: u32 = 2;
const FLAME_ANGLE_X: u32 = 4;
const FLAME_ANGLE_Z: u32 = 6;
const FLAME_OFFSET: u32 = 8;
const FLAME_SCALE: u32 = 0x14;

/// Reads the jets of the borgs and of what they shoot.
#[derive(Debug, Clone, Copy)]
pub(in crate::import) struct JetReader<'a> {
    pub executable: &'a DolExecutable,
    pub tables: &'a JetTables,
    pub bindings: &'a JetBindings,
}

impl JetReader<'_> {
    /// The jets a borg carries, which the function that starts it gives it one by one, then the records its parts carry, by their names.
    pub fn read(
        &self,
        setup: &BorgSetup,
        part_jets: &BTreeMap<String, u32>,
    ) -> Result<Vec<JetDefinition>, DolExecutableError> {
        let mut records = setup.second_arguments(self.executable, self.tables.maker)?;
        records.sort_unstable();
        records.dedup();
        let of_body = records.into_iter().map(|record| self.jet(record));
        let of_parts = part_jets.iter().map(|(part, &record)| {
            let mut jet = self.jet(record)?;
            for flame in &mut jet.flames {
                flame.part = Some(part.clone());
            }
            Ok(jet)
        });
        of_body.chain(of_parts).collect()
    }

    /// A jet by its record.
    pub fn jet(&self, record: u32) -> Result<JetDefinition, DolExecutableError> {
        let jet = self.tables.jets.offset(record * JET_SIZE);
        let count = self.executable.u16(jet.offset(JET_FLAME_COUNT))?;
        let flames = self.executable.pointer(jet.offset(JET_FLAMES))?;
        let flames = flames
            .into_iter()
            .flat_map(|flames| (0..u32::from(count)).map(move |flame| flames.offset(flame * FLAME_SIZE)));
        Ok(JetDefinition {
            number: self.executable.u16(jet.offset(JET_NUMBER))?.into(),
            flames: flames.map(|flame| self.flame(flame)).collect::<Result<_, _>>()?,
            flicker: self.bindings.flicker.clone(),
            turn_rate: self.bindings.turn_rate,
        })
    }

    fn flame(&self, flame: Address) -> Result<JetFlame, DolExecutableError> {
        let angle = |field| {
            let units = self.executable.i16(flame.offset(field))?;
            Ok::<_, DolExecutableError>(f32::from(units) * DEGREES_PER_UNIT)
        };
        Ok(JetFlame {
            picture: PictureReference {
                scene: self.bindings.scene.clone(),
                piece: self.executable.u8(flame.offset(FLAME_PIECE))?.into(),
            },
            // A flame without a joint has a negative number.
            joint: usize::try_from(self.executable.i8(flame.offset(FLAME_JOINT))?).ok(),
            part: None,
            offset: self.executable.vector3(flame.offset(FLAME_OFFSET))?,
            rotation: [angle(FLAME_ANGLE_X)?, 0.0, angle(FLAME_ANGLE_Z)?],
            bend: angle(FLAME_BEND)?,
            size: self.executable.f32(flame.offset(FLAME_SCALE))?,
        })
    }
}
