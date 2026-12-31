use glam::{Affine3A, Mat3A, Quat, Vec3, Vec3A};

/// How things go from where they were to where they are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformStep {
    /// The place that does not move when they only turn or change size.
    pub pivot: Vec3,
    /// How far they go.
    pub translation: Vec3,
    /// How they turn.
    pub rotation: Quat,
    /// How much larger they become along each axis.
    pub scale: Vec3,
    /// The axes of the scale.
    pub axes: Quat,
}

impl Default for TransformStep {
    fn default() -> Self {
        Self {
            pivot: Vec3::ZERO,
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
            axes: Quat::IDENTITY,
        }
    }
}

impl TransformStep {
    /// The whole step.
    #[must_use]
    pub fn matrix(&self) -> Affine3A {
        self.share(1.0)
    }

    /// A part of the step, 0 being nothing and 1 all of it.
    #[must_use]
    pub fn share(&self, share: f32) -> Affine3A {
        let rotation = Quat::IDENTITY.slerp(self.rotation, share);
        let scale = Vec3::ONE.lerp(self.scale, share);
        let axes = Mat3A::from_quat(self.axes);
        let turned = Mat3A::from_quat(rotation) * axes * Mat3A::from_diagonal(scale) * axes.transpose();
        Affine3A {
            matrix3: turned,
            translation: Vec3A::from(self.pivot + self.translation * share)
                - turned * Vec3A::from(self.pivot),
        }
    }

    /// Whether it does nothing.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.translation == Vec3::ZERO && self.rotation == Quat::IDENTITY && self.scale == Vec3::ONE
    }

    /// The same step seen from somewhere else, `there` going from here to there.
    #[must_use]
    pub fn seen_from(&self, there: Affine3A) -> Self {
        let (_, turn, _) = there.to_scale_rotation_translation();
        Self {
            pivot: there.transform_point3(self.pivot),
            translation: there.transform_vector3(self.translation),
            rotation: turn * self.rotation * turn.inverse(),
            scale: self.scale,
            axes: turn * self.axes,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_PI_2;

    use super::*;

    #[test]
    fn things_turn_and_grow_around_the_pivot() {
        let step = TransformStep {
            pivot: Vec3::X,
            rotation: Quat::from_rotation_z(FRAC_PI_2),
            scale: Vec3::new(2.0, 1.0, 1.0),
            ..TransformStep::default()
        };
        assert!(step.matrix().transform_point3(Vec3::X).abs_diff_eq(Vec3::X, 1e-6));
        let moved = step.matrix().transform_point3(Vec3::X * 2.0);
        assert!(moved.abs_diff_eq(Vec3::new(1.0, 2.0, 0.0), 1e-6), "{moved}");
        assert!(!step.is_still() && TransformStep::default().is_still());
    }

    #[test]
    fn a_share_of_a_step_is_on_the_way() {
        let step = TransformStep {
            translation: Vec3::Y * 4.0,
            rotation: Quat::from_rotation_z(FRAC_PI_2),
            ..TransformStep::default()
        };
        let half = step.share(0.5).transform_point3(Vec3::X);
        let expected = Quat::from_rotation_z(FRAC_PI_2 / 2.0) * Vec3::X + Vec3::Y * 2.0;
        assert!(half.abs_diff_eq(expected, 1e-6));
        assert_eq!(step.share(0.0).transform_point3(Vec3::ONE), Vec3::ONE);
    }

    #[test]
    fn a_step_is_the_same_from_everywhere() {
        let step = TransformStep {
            pivot: Vec3::new(1.0, 2.0, 3.0),
            translation: Vec3::Z,
            rotation: Quat::from_rotation_y(0.7),
            scale: Vec3::new(1.0, 3.0, 1.0),
            axes: Quat::from_rotation_x(0.3),
        };
        let there =
            Affine3A::from_rotation_translation(Quat::from_rotation_x(1.1), Vec3::new(4.0, 0.0, -2.0));
        let place = Vec3::new(-1.0, 0.5, 2.0);
        let seen = step
            .seen_from(there)
            .matrix()
            .transform_point3(there.transform_point3(place));
        let expected = there.transform_point3(step.matrix().transform_point3(place));
        assert!(seen.abs_diff_eq(expected, 1e-4), "{seen} {expected}");
    }
}
