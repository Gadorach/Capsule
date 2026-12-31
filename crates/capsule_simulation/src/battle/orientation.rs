use glam::{Mat3, Vec3};

/// Axes of something that points its Z axis along `way`, of length 1, with its Y axis as high as it can be.
pub(super) fn pointing_along(way: Vec3) -> Mat3 {
    pointing_with_height(way, Vec3::Y)
}

/// Axes of something that points its Z axis along `way`, of length 1, with its Y axis as close to `height` as it can be.
pub(super) fn pointing_with_height(way: Vec3, height: Vec3) -> Mat3 {
    let side = height.cross(way).try_normalize().unwrap_or(Vec3::X);
    Mat3::from_cols(side, way.cross(side), way)
}

/// Axes of something whose Y axis goes along `height`, of length 1, whatever the other two are.
pub(super) fn standing_along(height: Vec3) -> Mat3 {
    let side = height.any_orthonormal_vector();
    Mat3::from_cols(side, height, side.cross(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_stays_up() {
        let axes = pointing_along(Vec3::X);
        assert!(axes.z_axis.abs_diff_eq(Vec3::X, 0.001));
        assert!(axes.y_axis.abs_diff_eq(Vec3::Y, 0.001));
        assert!((axes.determinant() - 1.0).abs() < 0.001);
    }

    #[test]
    fn the_height_can_be_on_the_side() {
        let axes = pointing_with_height(Vec3::Z, Vec3::new(1.0, 0.0, 0.5));
        assert!(axes.y_axis.abs_diff_eq(Vec3::X, 0.001));
        assert!((axes.determinant() - 1.0).abs() < 0.001);
    }

    #[test]
    fn something_can_point_straight_up() {
        let axes = pointing_along(Vec3::Y);
        assert!(axes.z_axis.abs_diff_eq(Vec3::Y, 0.001));
        assert!((axes.determinant() - 1.0).abs() < 0.001);
    }

    #[test]
    fn something_can_stand_along_any_way() {
        let height = Vec3::new(1.0, 2.0, -3.0).normalize();
        let axes = standing_along(height);
        assert_eq!(axes.y_axis, height);
        assert!((axes.determinant() - 1.0).abs() < 1e-5);
    }
}
