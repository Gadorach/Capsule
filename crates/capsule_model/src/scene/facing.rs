use glam::{Affine3A, Mat3A, Vec3A};

/// Shortest side of a turn that still says where the top is.
const SMALLEST_SIDE: f32 = 1e-5;

/// Turns a joint to the camera around its place, its top staying as high as it can on the screen.
pub(super) fn turned_to_camera(joint: &Affine3A, view: &Affine3A) -> Affine3A {
    let seen = *view * *joint;
    let axes = seen.matrix3;
    let lengths = [axes.x_axis, axes.y_axis, axes.z_axis].map(Vec3A::length);
    let ahead = Vec3A::Z;
    let side = axes.y_axis.normalize_or_zero().cross(ahead);
    let side = if side.length() < SMALLEST_SIDE {
        Vec3A::X
    } else {
        side.normalize()
    };
    let turned = Mat3A::from_cols(
        side * lengths[0],
        ahead.cross(side) * lengths[1],
        ahead * lengths[2],
    );
    view.inverse()
        * Affine3A {
            matrix3: turned,
            translation: seen.translation,
        }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::view::look_at_mat4;
    use glam::{Quat, Vec3};

    use super::*;

    #[test]
    fn a_joint_faces_the_camera_and_keeps_its_size() {
        let eye = Vec3::new(100.0, 0.0, 0.0);
        let view = Affine3A::from_mat4(look_at_mat4(eye, Vec3::ZERO, Vec3::Y));
        let joint =
            Affine3A::from_scale_rotation_translation(Vec3::splat(2.0), Quat::from_rotation_y(0.3), Vec3::Y);
        let turned = turned_to_camera(&joint, &view);
        assert!(turned.translation.abs_diff_eq(Vec3A::Y, 1e-4));
        assert!(turned.matrix3.z_axis.abs_diff_eq(Vec3A::X * 2.0, 1e-4));
        assert!(turned.matrix3.y_axis.abs_diff_eq(Vec3A::Y * 2.0, 1e-4));
    }
}
