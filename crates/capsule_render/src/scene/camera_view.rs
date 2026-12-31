use glam::camera::rh::view;
use glam::{Mat4, Vec3};

use super::Lens;

/// Where the scene is seen from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraView {
    /// Place of the camera.
    pub eye: Vec3,
    /// Place the camera looks at.
    pub focus: Vec3,
    /// Turn of the camera to its right, in radians.
    pub roll: f32,
    /// The optics.
    pub lens: Lens,
}

impl CameraView {
    /// From the world to the camera, X to the right, Y up and Z backwards.
    #[must_use]
    pub fn view(&self) -> Mat4 {
        Mat4::from_rotation_z(self.roll) * view::look_at_mat4(self.eye, self.focus, Vec3::Y)
    }
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::{Framing, ScreenPart};

    use super::*;
    use crate::scene::LensShape;

    const VIEW: CameraView = CameraView {
        eye: Vec3::new(0.0, 0.0, 100.0),
        focus: Vec3::ZERO,
        roll: 0.0,
        lens: Lens {
            shape: LensShape::Perspective { field_of_view: 90.0 },
            near: 1.0,
            far: 1000.0,
        },
    };

    /// From the world to a picture of the original shape.
    fn seen(place: Vec3) -> Vec3 {
        let framing = Framing::new(ScreenPart::WHOLE, Framing::ORIGINAL_ASPECT_RATIO);
        (VIEW.lens.projection(framing) * VIEW.view()).project_point3(place)
    }

    #[test]
    fn near_places_are_deeper_than_far_ones() {
        let near = seen(Vec3::new(0.0, 0.0, 99.0));
        let far = seen(Vec3::new(0.0, 0.0, -900.0));
        assert!((near.z - 1.0).abs() < 1e-3 && far.z.abs() < 1e-3, "{near} {far}");
    }

    #[test]
    fn a_camera_turned_to_its_right_sees_the_world_turned_to_its_left() {
        let turned = CameraView {
            roll: std::f32::consts::FRAC_PI_2,
            ..VIEW
        };
        let place = turned.view().transform_point3(Vec3::X);
        assert!(place.abs_diff_eq(Vec3::new(0.0, 1.0, -100.0), 1e-3), "{place}");
    }

    #[test]
    fn right_and_up_are_right_and_up_on_the_screen() {
        let place = seen(Vec3::new(100.0 / 3.0, 25.0, 0.0));
        assert!(
            (place.x - 0.25).abs() < 1e-3 && (place.y - 0.25).abs() < 1e-3,
            "{place}"
        );
    }
}
