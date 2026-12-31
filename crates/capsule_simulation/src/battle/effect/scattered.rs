use glam::{Mat3, Quat, Vec3};

use super::Viewer;
use crate::battle::orientation::pointing_with_height;

/// Where the pieces an effect scatters around it are seen from, at some moment.
pub(super) struct ScatterScene {
    /// Centre of the effect.
    pub(super) centre: Vec3,
    /// How the effect is turned.
    pub(super) turn: Quat,
    /// What it is multiplied by.
    pub(super) size: f32,
    /// Moment of the colours that depend on the team, which is also its number.
    pub(super) team_frame: f32,
    /// Where it is seen from.
    pub(super) viewer: Viewer,
    /// Moment since the previous tick, from 0 to 1.
    pub(super) share: f32,
}

impl ScatterScene {
    /// The axes of a piece whose X axis is its way, and whose Z axis is on the side of the camera.
    pub(super) fn along(&self, way: Vec3, place: Vec3) -> Mat3 {
        let axes = pointing_with_height(way, self.viewer.eye - place);
        Mat3::from_cols(axes.z_axis, axes.x_axis, axes.y_axis)
    }

    /// A number between the one of the previous tick and the one of this tick.
    pub(super) fn between(&self, previous: f32, current: f32) -> f32 {
        previous + (current - previous) * self.share
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_along_its_way_shows_a_side_to_the_camera() {
        let scene = ScatterScene {
            centre: Vec3::ZERO,
            turn: Quat::IDENTITY,
            size: 1.0,
            team_frame: 0.0,
            viewer: Viewer {
                eye: Vec3::Y * 500.0,
                height: Vec3::Z,
            },
            share: 0.25,
        };
        let axes = scene.along(Vec3::Z, Vec3::ZERO);
        assert!(axes.x_axis.abs_diff_eq(Vec3::Z, 1e-5) && axes.z_axis.abs_diff_eq(Vec3::Y, 1e-5));
        assert_eq!(scene.between(2.0, 4.0), 2.5);
    }
}
