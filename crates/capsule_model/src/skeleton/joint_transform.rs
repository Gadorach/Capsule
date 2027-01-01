use glam::{Affine3A, Quat, Vec3};

use super::Joint;

/// Placement of a joint relative to its parent.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct JointTransform {
    pub(super) translation: Vec3,
    pub(super) rotation: Quat,
    pub(super) scale: Vec3,
}

impl JointTransform {
    /// The placement between this one and `other`, which counts for `share`.
    pub(super) fn mixed(&self, other: &Self, share: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, share),
            rotation: super::rotation::blend(self.rotation, other.rotation, share),
            scale: self.scale.lerp(other.scale, share),
        }
    }

    /// The placement on the other side of the body.
    pub(super) fn mirrored(self) -> Self {
        let [x, y, z, w] = self.rotation.to_array();
        Self {
            translation: self.translation.with_x(-self.translation.x),
            rotation: Quat::from_xyzw(x, -y, -z, w),
            scale: self.scale,
        }
    }

    /// The placement as a matrix.
    pub(super) fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

impl From<&Joint> for JointTransform {
    fn from(joint: &Joint) -> Self {
        Self {
            translation: joint.translation,
            rotation: Joint::rotation(joint.rotation),
            scale: joint.scale,
        }
    }
}
