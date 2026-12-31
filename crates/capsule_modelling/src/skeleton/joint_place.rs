use std::f32::consts::{PI, TAU};

use capsule_model::animation::{ChannelKind, JointChannel};
use capsule_model::skeleton::Joint;
use glam::{Affine3A, Mat3, Quat, Vec3};

/// Largest difference between two numbers that are the same, as a share of the largest one.
const STILL: f32 = 1.0e-5;
/// Least size that lets the way a joint is turned be known.
const LEAST_SIZE: f32 = 1.0e-6;

/// Largest difference between two places or sizes that are the same for the eye, as a share of the larger one.
const SAME_PLACE: f32 = 1.0e-3;
/// Largest angle between two turns that are the same for the eye, in radians.
const SAME_TURN: f32 = 4.0e-3;

/// Where a joint is from its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JointPlace {
    /// Its position.
    pub translation: Vec3,
    /// Its angles around X, Y and Z in radians, applied in that order.
    pub rotation: Vec3,
    /// Its size.
    pub scale: Vec3,
}

impl Default for JointPlace {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl JointPlace {
    /// Where a joint is at rest.
    #[must_use]
    pub const fn of(joint: &Joint) -> Self {
        Self {
            translation: joint.translation,
            rotation: joint.rotation,
            scale: joint.scale,
        }
    }

    /// Puts a joint there at rest.
    pub const fn give(&self, joint: &mut Joint) {
        joint.translation = self.translation;
        joint.rotation = self.rotation;
        joint.scale = self.scale;
    }

    /// Whether a joint is in the same place for the eye.
    pub(crate) fn is_near(&self, other: &Self) -> bool {
        let is_near = |first: Vec3, second: Vec3| {
            let largest = first.abs().max(second.abs()).max_element().max(1.0);
            first.abs_diff_eq(second, largest * SAME_PLACE)
        };
        let turn = Joint::rotation(self.rotation).angle_between(Joint::rotation(other.rotation));
        is_near(self.translation, other.translation) && is_near(self.scale, other.scale) && turn <= SAME_TURN
    }

    /// One of its numbers.
    #[must_use]
    pub fn value(&self, channel: JointChannel) -> f32 {
        let vector = match channel.kind {
            ChannelKind::Position => self.translation,
            ChannelKind::Rotation => self.rotation,
            ChannelKind::Size => self.scale,
        };
        vector[channel.axis]
    }

    /// The transform from the joint to its parent.
    #[must_use]
    pub fn matrix(&self) -> Affine3A {
        Joint::transform(self.translation, self.rotation, self.scale)
    }

    /// The place that a transform gives, with the angles and the signs that are the nearest to those of this one.
    ///
    /// The numbers that do not change stay exactly as they were.
    #[must_use]
    pub fn moved_to(&self, matrix: Affine3A) -> Self {
        let axes = Mat3::from(matrix.matrix3);
        let mut scale =
            Vec3::from_array([0, 1, 2].map(|axis| axes.col(axis).length().copysign(self.scale[axis])));
        if axes.determinant() * scale.element_product() < 0.0 {
            scale.x = -scale.x;
        }
        let rotation = if scale.abs().min_element() > LEAST_SIZE {
            let turn = Mat3::from_cols(
                axes.x_axis / scale.x,
                axes.y_axis / scale.y,
                axes.z_axis / scale.z,
            );
            nearest_angles(Joint::angles(Quat::from_mat3(&turn).normalize()), self.rotation)
        } else {
            self.rotation
        };
        Self {
            translation: kept(matrix.translation.into(), self.translation),
            rotation: kept(rotation, self.rotation),
            scale: kept(scale, self.scale),
        }
    }
}

/// The old numbers when the new ones are the same but for their rounding.
fn kept(new: Vec3, old: Vec3) -> Vec3 {
    let largest = old.abs().max_element().max(1.0);
    if new.abs_diff_eq(old, largest * STILL) {
        old
    } else {
        new
    }
}

/// The angles that make the same turn as some others, and that are the nearest to old ones.
fn nearest_angles(angles: Vec3, old: Vec3) -> Vec3 {
    let near = |angles: Vec3| angles - ((angles - old) / TAU).round() * TAU;
    let other = Vec3::new(angles.x + PI, PI - angles.y, angles.z + PI);
    let [first, second] = [angles, other].map(near);
    if (first - old).length_squared() <= (second - old).length_squared() {
        first
    } else {
        second
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLACE: JointPlace = JointPlace {
        translation: Vec3::new(1.0, 2.0, 3.0),
        rotation: Vec3::new(0.3, 2.4, -4.0),
        scale: Vec3::new(1.0, 1.0, -2.0),
    };

    #[test]
    fn a_place_that_does_not_change_keeps_its_numbers() {
        assert_eq!(PLACE.moved_to(PLACE.matrix()), PLACE);
    }

    #[test]
    fn a_place_that_turns_has_near_angles() {
        let turned = JointPlace {
            rotation: PLACE.rotation + Vec3::new(0.1, 0.2, -0.1),
            ..PLACE
        };
        let found = PLACE.moved_to(turned.matrix());
        assert!(found.rotation.abs_diff_eq(turned.rotation, 1e-4), "{found:?}");
        assert_eq!((found.translation, found.scale), (PLACE.translation, PLACE.scale));
    }

    #[test]
    fn a_place_is_near_another_one_whatever_its_angles_are_called() {
        let same = JointPlace {
            rotation: PLACE.rotation + Vec3::new(PI, 0.0, TAU),
            ..PLACE
        };
        let same = JointPlace {
            rotation: Vec3::new(same.rotation.x, PI - PLACE.rotation.y, PLACE.rotation.z + PI),
            ..same
        };
        assert!(PLACE.is_near(&same));
        let other = JointPlace {
            rotation: PLACE.rotation + Vec3::X * 0.1,
            ..PLACE
        };
        assert!(!PLACE.is_near(&other));
    }

    #[test]
    fn a_joint_without_size_keeps_its_angles() {
        let flat = JointPlace {
            scale: Vec3::new(0.0, 1.0, 1.0),
            ..PLACE
        };
        let found = PLACE.moved_to(flat.matrix());
        assert_eq!(found.rotation, PLACE.rotation);
        assert_eq!(found.scale.x.abs(), 0.0);
    }
}
