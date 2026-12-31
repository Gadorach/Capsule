/// Bits after the point of the coefficients.
const FRACTION_BITS: i32 = 16;
const ONE: f64 = (1 << FRACTION_BITS) as f64;
/// Half of the last place, which rounds a value.
const HALF: i32 = 1 << (FRACTION_BITS - 1);
/// Brightness of the black, the white being at 235.
const BLACK: i32 = 16;
/// Tint of what has no colour.
const GREY: i32 = 128;
const MAXIMUM: i32 = 255;

/// Coefficients of the usual television colours.
const BRIGHTNESS: i32 = fraction(255.0 / 219.0);
const RED_FROM_RED: i32 = fraction(1.596_027);
const GREEN_FROM_RED: i32 = fraction(0.812_968);
const GREEN_FROM_BLUE: i32 = fraction(0.391_762);
const BLUE_FROM_BLUE: i32 = fraction(2.017_232);

const fn fraction(value: f64) -> i32 {
    (value * ONE + 0.5) as i32
}

/// A tint, ready for all the pixels that share it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tint {
    red: i32,
    green: i32,
    blue: i32,
}

impl Tint {
    /// The tint of a difference with the blue and of one with the red.
    pub(super) const fn new(blue: u8, red: u8) -> Self {
        let (blue, red) = (blue as i32 - GREY, red as i32 - GREY);
        Self {
            red: RED_FROM_RED * red + HALF,
            green: HALF - GREEN_FROM_RED * red - GREEN_FROM_BLUE * blue,
            blue: BLUE_FROM_BLUE * blue + HALF,
        }
    }

    /// Red, green, blue and opacity of a pixel of the tint.
    pub(super) fn pixel(self, brightness: u8) -> [u8; 4] {
        let light = (i32::from(brightness) - BLACK) * BRIGHTNESS;
        let channel = |tint: i32| ((light + tint) >> FRACTION_BITS).clamp(0, MAXIMUM) as u8;
        [
            channel(self.red),
            channel(self.green),
            channel(self.blue),
            u8::MAX,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_are_those_of_the_television() {
        assert_eq!(Tint::new(128, 128).pixel(16), [0, 0, 0, 255]);
        assert_eq!(Tint::new(128, 128).pixel(235), [255, 255, 255, 255]);
        assert_eq!(Tint::new(128, 128).pixel(255), [255, 255, 255, 255]);
        let [red, green, blue, _] = Tint::new(90, 240).pixel(81);
        assert!(red >= 253 && green <= 1 && blue <= 1, "{red} {green} {blue}");
    }
}
