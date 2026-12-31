use glam::{Affine3A, Mat3A, Vec3A};

/// Cosine of the largest turn of an axis in one tick that has something in between, a little over a right angle.
const LARGEST_TURN: f32 = -0.1;

/// A transform between two that are close, `share` going from 0 to 1.
///
/// The axes turn without getting shorter, and when one turns by much more than a right angle all are already at their end.
#[must_use]
pub fn transform_between(from: &Affine3A, to: &Affine3A, share: f32) -> Affine3A {
    let axes = [
        (from.matrix3.x_axis, to.matrix3.x_axis),
        (from.matrix3.y_axis, to.matrix3.y_axis),
        (from.matrix3.z_axis, to.matrix3.z_axis),
    ];
    let turns_around =
        |(from, to): &(Vec3A, Vec3A)| from.dot(*to) < LARGEST_TURN * from.length() * to.length();
    let matrix3 = if axes.iter().any(turns_around) {
        to.matrix3
    } else {
        let [x, y, z] = axes.map(|(from, to)| axis_between(from, to, share));
        Mat3A::from_cols(x, y, z)
    };
    Affine3A {
        matrix3,
        translation: from.translation.lerp(to.translation, share),
    }
}

fn axis_between(from: Vec3A, to: Vec3A, share: f32) -> Vec3A {
    let length = from.length() * (1.0 - share) + to.length() * share;
    from.lerp(to, share).normalize_or_zero() * length
}

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

    use glam::Vec3;

    use super::*;

    #[test]
    fn half_a_turn_keeps_the_size() {
        let from = Affine3A::from_scale(Vec3::splat(2.0));
        let to = from * Affine3A::from_rotation_y(FRAC_PI_2);
        let middle = transform_between(&from, &to, 0.5);
        let expected = from * Affine3A::from_rotation_y(FRAC_PI_4);
        assert!(middle.abs_diff_eq(expected, 1e-5), "{middle}");
    }

    #[test]
    fn what_turns_around_is_never_flat() {
        let from = Affine3A::IDENTITY;
        let to = Affine3A::from_rotation_y(PI) * Affine3A::from_translation(Vec3::Y * 4.0);
        let middle = transform_between(&from, &to, 0.5);
        assert_eq!(middle.matrix3, to.matrix3);
        assert!(middle.translation.abs_diff_eq(Vec3A::Y * 2.0, 1e-5));
    }

    #[test]
    fn what_has_no_size_grows() {
        let from = Affine3A::from_scale(Vec3::ZERO);
        let middle = transform_between(&from, &Affine3A::IDENTITY, 0.5);
        assert!(middle.abs_diff_eq(Affine3A::from_scale(Vec3::splat(0.5)), 1e-5));
    }
}
