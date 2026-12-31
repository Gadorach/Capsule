use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::LightFadeBindings;
use crate::definition::LightFade;
use crate::definition::common::DefinitionId;

const FADE_SIZE: u32 = 0x08;
const FADE_CHANGE_TICKS: u32 = 0x00;
const FADE_RETURN_TICKS: u32 = 0x01;
const FADE_HOLD_TICKS: u32 = 0x02;
const FADE_COLOURS: u32 = 0x04;

/// Size of a colour: a byte for each component, then one nothing reads.
const COLOUR_SIZE: u32 = 4;
/// Position of the blue component.
const BLUE: u32 = 2;
const FULL_COMPONENT: f32 = 255.0;

/// Reads how the lights of a battle change for a while, by the identifiers these changes are given.
pub(super) fn read_light_fades(
    executable: &DolExecutable,
    fades: Address,
    bindings: &LightFadeBindings,
) -> Result<Vec<(DefinitionId, LightFade)>, DolExecutableError> {
    let read = |number: u32| {
        let fade = fades.offset(number * FADE_SIZE);
        let list = executable.pointer(fade.offset(FADE_COLOURS))?;
        let colours = list.iter().flat_map(|list| {
            let lights = 0..bindings.light_count;
            lights.map(|light| read_colour(executable, list.offset(light * COLOUR_SIZE)))
        });
        Ok::<_, DolExecutableError>(LightFade {
            change_ticks: executable.u8(fade.offset(FADE_CHANGE_TICKS))?.into(),
            hold_ticks: executable.u16(fade.offset(FADE_HOLD_TICKS))?.into(),
            return_ticks: executable.u8(fade.offset(FADE_RETURN_TICKS))?.into(),
            colours: colours.collect::<Result<_, _>>()?,
        })
    };
    let fades = bindings.ids.iter().zip(0..);
    fades
        .map(|(id, number)| Ok((id.clone(), read(number)?)))
        .collect()
}

fn read_colour(executable: &DolExecutable, colour: Address) -> Result<[f32; 3], DolExecutableError> {
    let component =
        |at| Ok::<_, DolExecutableError>(f32::from(executable.u8(colour.offset(at))?) / FULL_COMPONENT);
    Ok([component(0)?, component(1)?, component(BLUE)?])
}
