use glam::Vec3;

const DISTANCE_GENTLE: u32 = 1;
const DISTANCE_MEDIUM: u32 = 2;
const DISTANCE_STEEP: u32 = 3;

const CONE_FLAT: u32 = 1;
const CONE_COSINE: u32 = 2;
const CONE_SQUARED_COSINE: u32 = 3;
const CONE_SHARP: u32 = 4;
const CONE_RING: u32 = 5;
const CONE_WIDE_RING: u32 = 6;
const CONE_WIDEST_ANGLE: f32 = 90.0;
/// Slope that turns the flat cone into a sharp edge.
const CONE_FLAT_SLOPE: f32 = 1000.0;

/// How a light weakens with the angle and the distance.
///
/// The strength is one polynomial of the cosine of the angle divided by one polynomial of the distance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attenuation {
    /// Coefficients for the angle, from the constant up.
    pub angle: Vec3,
    /// Coefficients for the distance, from the constant up.
    pub distance: Vec3,
}

impl Attenuation {
    /// A light that never weakens.
    pub const NONE: Self = Self {
        angle: Vec3::X,
        distance: Vec3::X,
    };

    /// Coefficients for a light `brightness` strong at `reference` away.
    #[must_use]
    pub fn distance_curve(reference: f32, brightness: f32, function: u32) -> Vec3 {
        if reference <= 0.0 || brightness <= 0.0 || brightness >= 1.0 {
            return Vec3::X;
        }
        let slope = (1.0 - brightness) / (brightness * reference);
        match function {
            DISTANCE_GENTLE => Vec3::new(1.0, slope, 0.0),
            DISTANCE_MEDIUM => Vec3::new(1.0, 0.5 * slope, 0.5 * slope / reference),
            DISTANCE_STEEP => Vec3::new(1.0, 0.0, slope / reference),
            _ => Vec3::X,
        }
    }

    /// Coefficients for a cone `half_angle` degrees wide on each side.
    #[must_use]
    pub fn cone_curve(half_angle: f32, function: u32) -> Vec3 {
        if half_angle <= 0.0 || half_angle > CONE_WIDEST_ANGLE {
            return Vec3::X;
        }
        let edge = libm::cosf(half_angle.to_radians());
        let inside = 1.0 - edge;
        let squared = inside * inside;
        match function {
            CONE_FLAT => Vec3::new(-CONE_FLAT_SLOPE * edge, CONE_FLAT_SLOPE, 0.0),
            CONE_COSINE => Vec3::new(-edge, 1.0, 0.0) / inside,
            CONE_SQUARED_COSINE => Vec3::new(0.0, -edge, 1.0) / inside,
            CONE_SHARP => Vec3::new(edge * (edge - 2.0), 2.0, -1.0) / squared,
            CONE_RING => Vec3::new(-4.0 * edge, 4.0 * (1.0 + edge), -4.0) / squared,
            CONE_WIDE_RING => Vec3::X + Vec3::new(-2.0 * edge * edge, 4.0 * edge, -2.0) / squared,
            _ => Vec3::X,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polynomial(coefficients: Vec3, value: f32) -> f32 {
        coefficients.dot(Vec3::new(1.0, value, value * value))
    }

    #[test]
    fn the_reference_brightness_is_reached_at_the_reference_distance() {
        for function in [DISTANCE_GENTLE, DISTANCE_MEDIUM, DISTANCE_STEEP] {
            let curve = Attenuation::distance_curve(50.0, 0.25, function);
            assert!(
                (polynomial(curve, 50.0).recip() - 0.25).abs() < 1e-5,
                "function {function}"
            );
        }
    }

    #[test]
    fn a_cone_is_bright_in_the_middle_and_dark_at_its_edge() {
        for function in [CONE_COSINE, CONE_SQUARED_COSINE, CONE_SHARP] {
            let curve = Attenuation::cone_curve(30.0, function);
            assert!((polynomial(curve, 1.0) - 1.0).abs() < 1e-3, "function {function}");
            assert!(
                polynomial(curve, libm::cosf(30.0_f32.to_radians())).abs() < 1e-3,
                "function {function}"
            );
        }
    }
}
