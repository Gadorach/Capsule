use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3, Vec3A, Vec4};

/// A position, a direction or a size, in single precision.
pub(super) const fn vector(value: ufbx::Vec3) -> Vec3 {
    Vec3::new(value.x as f32, value.y as f32, value.z as f32)
}

/// Texture coordinates, in single precision.
pub(super) const fn coordinates(value: ufbx::Vec2) -> Vec2 {
    Vec2::new(value.x as f32, value.y as f32)
}

/// A colour with its opacity, in single precision.
pub(super) const fn colour(value: ufbx::Vec4) -> Vec4 {
    Vec4::new(value.x as f32, value.y as f32, value.z as f32, value.w as f32)
}

/// A rotation, in single precision.
pub(super) const fn rotation(value: ufbx::Quat) -> Quat {
    Quat::from_xyzw(value.x as f32, value.y as f32, value.z as f32, value.w as f32)
}

/// A transform, in single precision.
pub(super) const fn transform(value: &ufbx::Matrix) -> Affine3A {
    Affine3A {
        matrix3: Mat3A::from_cols(
            Vec3A::new(value.m00 as f32, value.m10 as f32, value.m20 as f32),
            Vec3A::new(value.m01 as f32, value.m11 as f32, value.m21 as f32),
            Vec3A::new(value.m02 as f32, value.m12 as f32, value.m22 as f32),
        ),
        translation: Vec3A::new(value.m03 as f32, value.m13 as f32, value.m23 as f32),
    }
}
