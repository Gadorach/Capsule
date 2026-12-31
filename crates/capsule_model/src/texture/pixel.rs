//! Conversions from the console's packed colours.

use super::PackedChannel;

/// Red, green, blue and alpha.
pub(crate) type Rgba = [u8; 4];

const OPAQUE: u8 = 0xff;
/// What a pixel that nothing shows is.
pub(super) const TRANSPARENT: Rgba = [0; 4];
const RGB5_FLAG: u16 = 0x8000;

const RGB565_CHANNELS: [PackedChannel; 3] = [channel(11, 5), channel(5, 6), channel(0, 5)];
const RGB5_CHANNELS: [PackedChannel; 3] = [channel(10, 5), channel(5, 5), channel(0, 5)];
const RGB4A3_CHANNELS: [PackedChannel; 4] = [channel(8, 4), channel(4, 4), channel(0, 4), channel(12, 3)];
const RGBA4_CHANNELS: [PackedChannel; 4] = [channel(12, 4), channel(8, 4), channel(4, 4), channel(0, 4)];
const RGBA6_CHANNELS: [PackedChannel; 4] = [channel(18, 6), channel(12, 6), channel(6, 6), channel(0, 6)];

const fn channel(lowest_bit: u32, bits: u32) -> PackedChannel {
    PackedChannel { lowest_bit, bits }
}

pub(crate) const fn grey(intensity: u8, alpha: u8) -> Rgba {
    [intensity, intensity, intensity, alpha]
}

pub(crate) fn rgb565(value: u16) -> Rgba {
    opaque(value, RGB565_CHANNELS)
}

/// Where the red, the green and the blue of a packed colour are, the first one being the highest.
pub(super) const fn rgb565_channels() -> [PackedChannel; 3] {
    RGB565_CHANNELS
}

/// Five bits per channel when opaque, four bits per channel and three of alpha otherwise.
pub(crate) fn rgb5a3(value: u16) -> Rgba {
    if value & RGB5_FLAG != 0 {
        opaque(value, RGB5_CHANNELS)
    } else {
        RGB4A3_CHANNELS.map(|channel| channel.read(value.into()))
    }
}

/// The packed colour that is exactly a colour, if there is one.
pub(super) fn exact_rgb565(colour: Rgba) -> Option<u16> {
    exact(packed(colour, &RGB565_CHANNELS), colour, rgb565)
}

/// The packed colour that is exactly a colour, if there is one.
pub(super) fn exact_rgb5a3(colour: Rgba) -> Option<u16> {
    let opaque = RGB5_FLAG | packed(colour, &RGB5_CHANNELS);
    exact(opaque, colour, rgb5a3).or_else(|| exact(packed(colour, &RGB4A3_CHANNELS), colour, rgb5a3))
}

/// The byte that is exactly a grey as opaque as it is light, if there is one.
pub(super) fn exact_intensity(colour: Rgba) -> Option<u8> {
    (colour == grey(colour[0], colour[0])).then_some(colour[0])
}

/// The packed opacity and grey that are exactly a colour, if there are some.
pub(super) fn exact_grey([red, green, blue, alpha]: Rgba) -> Option<u16> {
    (red == green && red == blue).then_some(u16::from_be_bytes([alpha, red]))
}

pub(crate) fn rgba4(value: u16) -> Rgba {
    RGBA4_CHANNELS.map(|channel| channel.read(value.into()))
}

/// Six bits per channel, in three bytes.
pub(crate) fn rgba6(bytes: [u8; 3]) -> Rgba {
    let [high, middle, low] = bytes;
    let packed = u32::from_be_bytes([0, high, middle, low]);
    RGBA6_CHANNELS.map(|channel| channel.read(packed))
}

fn packed(colour: Rgba, channels: &[PackedChannel]) -> u16 {
    let bits = channels
        .iter()
        .zip(colour)
        .map(|(channel, value)| channel.packed(value));
    bits.fold(0, |all, bits| all | bits) as u16
}

fn exact(value: u16, colour: Rgba, read: fn(u16) -> Rgba) -> Option<u16> {
    (read(value) == colour).then_some(value)
}

fn opaque(value: u16, channels: [PackedChannel; 3]) -> Rgba {
    let [red, green, blue] = channels.map(|channel| channel.read(value.into()));
    [red, green, blue, OPAQUE]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_bit_selects_the_opaque_layout() {
        assert_eq!(rgb5a3(0xffff), [0xff; 4]);
        assert_eq!(rgb5a3(0x0f00), [0xff, 0, 0, 0]);
        assert_eq!(rgb5a3(0x7000), [0, 0, 0, 0xff]);
        assert_eq!(rgb565(0xf800), [0xff, 0, 0, 0xff]);
        assert_eq!(rgb565(0x07e0), [0, 0xff, 0, 0xff]);
    }

    #[test]
    fn colours_of_four_channels_are_unpacked() {
        assert_eq!(rgba4(0xf0a1), [0xff, 0, 0xaa, 0x11]);
        assert_eq!(rgba6([0b1111_1100, 0b0000_1111, 0b1100_0000]), [0xff, 0, 0xff, 0]);
    }
}
