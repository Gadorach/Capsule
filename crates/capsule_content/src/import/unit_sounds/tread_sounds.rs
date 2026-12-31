use capsule_disc::executable::{DolExecutable, DolExecutableError};

use super::{BorgSoundBindings, UnitSoundTables};
use crate::definition::audio::SoundName;
use crate::definition::borg::sounds::BorgSounds;
use crate::import::BorgKind;

const SOUND_SIZE: u32 = 2;
const WORD_SIZE: u32 = 4;
/// Bit of a kind of step that is heard from close by.
const NEAR: u8 = 0x80;

/// The sounds of a borg besides those of its clips.
pub(in crate::import) fn read_borg_sounds(
    executable: &DolExecutable,
    tables: &UnitSoundTables,
    bindings: &BorgSoundBindings,
    borg: BorgKind,
    is_mute: bool,
) -> Result<BorgSounds, DolExecutableError> {
    let kind = match executable.table_pointer(tables.treads, borg.family)? {
        Some(kinds) => executable.u8(kinds.offset(borg.variant))?,
        None => 0,
    };
    let tread = tables.tread_sounds.offset(u32::from(kind & !NEAR) * SOUND_SIZE);
    let fall = executable.u32(tables.falls.offset(borg.family * WORD_SIZE))?;
    Ok(BorgSounds {
        tread: Some(SoundName::Number(executable.i16(tread)?.into())),
        tread_is_near: kind & NEAR != 0,
        fall: Some(SoundName::Number(fall.into())),
        rebound: Some(bindings.rebound_of(borg)),
        hums: bindings.hums_of(borg),
        power: bindings.power_of(borg),
        is_mute,
    })
}
