use capsule_disc::executable::{Address, DolExecutable, DolExecutableError};

use super::script_table::BODY_SIZES;

/// Sizes of body the clips are made for, in the table of the body.
const CLIP_SIZES: u32 = 0x58;
const OWN_SIZE: u32 = 0x68;
const FLOAT_SIZE: u32 = 4;

/// Size of a borg compared with each size the clips are made for.
pub(super) fn read_clip_scales(
    executable: &DolExecutable,
    body: Address,
) -> Result<[f32; BODY_SIZES], DolExecutableError> {
    let own = executable.f32(body.offset(OWN_SIZE))?;
    let mut scales = [1.0; BODY_SIZES];
    for (address, scale) in (0..)
        .map(|index| body.offset(CLIP_SIZES + index * FLOAT_SIZE))
        .zip(&mut scales)
    {
        let size = executable.f32(address)?;
        if size > 0.0 && own > 0.0 {
            *scale = own / size;
        }
    }
    Ok(scales)
}
