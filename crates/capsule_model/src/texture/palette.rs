use capsule_disc::bytes::{ByteView, OutOfBounds};

use super::pixel::{Rgba, grey, rgb5a3, rgb565};

const COLOUR_SIZE: usize = 2;
const FORMAT_INTENSITY_ALPHA: u32 = 0;
const FORMAT_RGB565: u32 = 1;

/// Reads the colours an indexed texture refers to.
pub(crate) fn read_palette(
    data: ByteView,
    offset: usize,
    count: usize,
    format: u32,
) -> Result<Vec<Rgba>, OutOfBounds> {
    (0..count)
        .map(|index| {
            let value = data.u16(offset + index * COLOUR_SIZE)?;
            Ok(match format {
                FORMAT_INTENSITY_ALPHA => {
                    let [alpha, intensity] = value.to_be_bytes();
                    grey(intensity, alpha)
                }
                FORMAT_RGB565 => rgb565(value),
                _ => rgb5a3(value),
            })
        })
        .collect()
}
