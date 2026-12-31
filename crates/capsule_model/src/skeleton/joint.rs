use std::f32::consts::TAU;

use glam::{Affine3A, EulerRot, Quat, Vec3};

/// One joint of a skeleton, at rest.
#[derive(Debug, Clone, PartialEq)]
pub struct Joint {
    /// Joint this one follows.
    pub parent: Option<usize>,
    /// Part of the model the joint belongs to, the body being part 0.
    pub part: usize,
    /// Position relative to the parent.
    pub translation: Vec3,
    /// Angles around X, Y and Z in radians, applied in that order.
    pub rotation: Vec3,
    /// Size relative to the parent.
    pub scale: Vec3,
    /// Transform from the model at rest to the joint.
    pub inverse_bind: Affine3A,
}

impl Joint {
    /// The transform made of a translation, angles and a scale.
    #[must_use]
    pub fn transform(translation: Vec3, rotation: Vec3, scale: Vec3) -> Affine3A {
        Affine3A::from_scale_rotation_translation(scale, Self::rotation(rotation), translation)
    }

    /// The rotation made of angles around X, Y and Z in radians, applied in that order.
    #[must_use]
    pub fn rotation(angles: Vec3) -> Quat {
        Quat::from_euler(EulerRot::ZYX, angles.z, angles.y, angles.x)
    }

    /// The angles around X, Y and Z in radians that make a rotation, applied in that order.
    #[must_use]
    pub fn angles(rotation: Quat) -> Vec3 {
        let (_, y, x) = rotation.to_euler(EulerRot::ZYX);
        // Close to a quarter turn around Y, the two other angles are only exact together.
        let rest = rotation * Self::rotation(Vec3::new(x, y, 0.0)).inverse();
        let z = 2.0 * libm::atan2f(rest.z, rest.w);
        let whole_turns = (z / TAU).round();
        Vec3::new(x, y, z - whole_turns * TAU)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn the_angles_of_a_rotation_make_it_again() {
        let angles = Vec3::new(0.4, -0.7, 2.1);
        let found = Joint::angles(Joint::rotation(angles));
        assert!(found.abs_diff_eq(angles, 1e-5), "{found}");
        for y in [FRAC_PI_2, -FRAC_PI_2, FRAC_PI_2 - 2e-6] {
            let rotation = Joint::rotation(Vec3::new(1.5, y, 1.6));
            let again = Joint::rotation(Joint::angles(rotation));
            assert!(rotation.angle_between(again) < 2e-3, "{y}: {rotation} {again}");
        }
    }

    #[test]
    fn angles_apply_around_x_first_and_z_last() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let transform = Joint::transform(Vec3::ZERO, Vec3::new(quarter, 0.0, quarter), Vec3::ONE);
        let moved = transform.transform_point3(Vec3::Y);
        assert!(moved.abs_diff_eq(Vec3::Z, 1e-6), "{moved}");
        let moved = transform.transform_point3(Vec3::X);
        assert!(moved.abs_diff_eq(Vec3::Y, 1e-6), "{moved}");
    }
}
