use glam::Vec3;

/// Below this, colours are proportional to light; above, they follow a power.
const DARK_LIGHT: f32 = 0.003_130_8;
const DARK_SLOPE: f32 = 12.92;
const BRIGHT_SCALE: f32 = 1.055;
const BRIGHT_SHIFT: f32 = 0.055;
const BRIGHT_POWER: f32 = 1.0 / 2.4;

/// The colour a screen shows for an amount of light, which is what modelling programs store.
pub(crate) fn displayed(light: Vec3) -> Vec3 {
    light.map(|light| {
        if light <= DARK_LIGHT {
            light * DARK_SLOPE
        } else {
            BRIGHT_SCALE * libm::powf(light, BRIGHT_POWER) - BRIGHT_SHIFT
        }
    })
}

/// The amount of light that a screen shows as a colour.
pub(crate) fn lit(colour: Vec3) -> Vec3 {
    colour.map(|colour| {
        if colour <= DARK_LIGHT * DARK_SLOPE {
            colour / DARK_SLOPE
        } else {
            libm::powf((colour + BRIGHT_SHIFT) / BRIGHT_SCALE, BRIGHT_POWER.recip())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_and_white_stay_what_they_are() {
        assert_eq!(displayed(Vec3::ZERO), Vec3::ZERO);
        assert!(displayed(Vec3::ONE).abs_diff_eq(Vec3::ONE, 1e-6));
        let middle = displayed(Vec3::splat(0.214)).x;
        assert!((middle - 0.5).abs() < 1e-3, "{middle}");
    }

    #[test]
    fn a_colour_goes_to_light_and_back() {
        for colour in [Vec3::ZERO, Vec3::new(0.02, 0.5, 0.9), Vec3::ONE] {
            assert!(displayed(lit(colour)).abs_diff_eq(colour, 1e-5));
        }
    }
}
