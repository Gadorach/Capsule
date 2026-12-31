use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use crate::definition::common::DefinitionId;
use crate::definition::{GlowDefinition, GlowKey};

/// Size of the address of a glow.
const ADDRESS_SIZE: u32 = 4;
const KEY_SIZE: u32 = 0x0c;
const KEY_TICK: u32 = 0x00;
const KEY_COLOUR: u32 = 0x04;
const KEY_FLAGS: u32 = 0x08;

/// Flags of the last key.
const IS_LAST: u32 = 0xf000_0000;
/// Number of keys it goes back at the last one, or 0 when it ends there.
const STEPS_BACK: u32 = 0xff;

/// Position of the green component in a colour.
const GREEN: u32 = 1;
/// Position of the blue component in a colour.
const BLUE: u32 = 2;
const FULL_COMPONENT: f32 = 255.0;

/// Reads the colours added to the units for a moment, by the identifiers they are given.
pub(super) fn read_glows(
    executable: &DolExecutable,
    glows: Address,
    ids: &[DefinitionId],
) -> Result<Vec<(DefinitionId, GlowDefinition)>, DolExecutableError> {
    let glows = ids.iter().zip(0..).map(|(id, number)| {
        let keys = Address(executable.u32(glows.offset(number * ADDRESS_SIZE))?);
        Ok((id.clone(), read_glow(executable, keys)?))
    });
    glows.collect()
}

fn read_glow(executable: &DolExecutable, mut key: Address) -> Result<GlowDefinition, DolExecutableError> {
    let mut keys = Vec::new();
    loop {
        let component = |at: u32| {
            let component = executable.u8(key.offset(KEY_COLOUR + at))?;
            Ok::<_, DolExecutableError>(f32::from(component) / FULL_COMPONENT)
        };
        keys.push(GlowKey {
            tick: executable.f32(key.offset(KEY_TICK))?,
            colour: [component(0)?, component(GREEN)?, component(BLUE)?],
        });
        let flags = executable.u32(key.offset(KEY_FLAGS))?;
        if flags & IS_LAST != 0 {
            let steps_back = (flags & STEPS_BACK) as usize;
            let repeats_from = (steps_back > 0).then(|| (keys.len() - 1).saturating_sub(steps_back));
            return Ok(GlowDefinition { keys, repeats_from });
        }
        key = key.offset(KEY_SIZE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: Address = Address(0x8000_1000);
    const FIRST: u32 = 0x8000_1008;

    fn key(tick: f32, colour: u32, flags: u32) -> Vec<u8> {
        [tick.to_bits(), colour, flags]
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect()
    }

    fn read(keys: [Vec<u8>; 3]) -> Vec<(DefinitionId, GlowDefinition)> {
        let second = FIRST + 2 * KEY_SIZE;
        let mut bytes: Vec<u8> = [FIRST, second]
            .iter()
            .flat_map(|word| word.to_be_bytes())
            .collect();
        bytes.extend(keys.concat());
        let executable = DolExecutable::new([(TABLE, bytes)]);
        let ids = ["once", "always"].map(|id| id.parse().expect("a valid identifier"));
        read_glows(&executable, TABLE, &ids).expect("two glows")
    }

    #[test]
    fn a_glow_stops_at_its_last_key() {
        let glows = read([
            key(0.0, 0xff00_00ff, 0),
            key(8.0, 0x0000_ffff, 0xf000_0000),
            key(0.0, 0xffff_ffff, 0xff00_0000),
        ]);
        let once = &glows[0].1;
        assert_eq!(once.repeats_from, None);
        assert_eq!(once.keys.len(), 2);
        assert_eq!((once.keys[1].tick, once.keys[1].colour), (8.0, [0.0, 0.0, 1.0]));
        assert_eq!(glows[1].1.keys.len(), 1);
    }

    #[test]
    fn a_glow_can_go_back_to_an_earlier_key() {
        let glows = read([key(0.0, 0, 0), key(4.0, 0, 0xf000_0001), key(0.0, 0, 0xf000_0000)]);
        assert_eq!(glows[0].1.repeats_from, Some(0));
    }
}
