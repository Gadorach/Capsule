use capsule_model::scene::{CameraMoment, ScreenPart};
use capsule_render::scene::{CameraView, Lens, LensShape};
use capsule_screen::board::FLAT_SIZE;
use glam::{Affine3A, Quat, Vec2, Vec3};

use super::LayerFrame;
use crate::screen::moment::seen_from;

/// Least length of what is across the way a camera looks and the vertical, for the picture to have an upright.
const LEAST_ACROSS: f32 = 1.0e-4;

/// Where the places of a layer are in the world that all the layers of a screen share.
///
/// The world is the one of the main layer, and each other layer is put where it covers what it does on the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerSpace {
    /// From the layer to the world, once its places are squashed.
    pose: Affine3A,
    /// How many times larger than in the layer things are in the world.
    size: f32,
    /// What brings the units of a flat layer, which are not square, to square ones.
    squash: Vec3,
}

impl LayerSpace {
    /// The space of a layer seen from a camera, or flat, in the world of another one.
    ///
    /// `hung` is where the picture of the main layer is, or nothing for the main layer itself.
    pub fn new(
        [main, own]: [Option<&CameraMoment>; 2],
        [main_part, part]: [ScreenPart; 2],
        hung: Option<LayerFrame>,
    ) -> Self {
        let flat = FLAT_SIZE.with_x(LayerFrame::FLAT.size.x) / FLAT_SIZE;
        let squash = own.map_or(flat.extend(1.0), |_| Vec3::ONE);
        let Some(hung) = hung else {
            return Self {
                pose: Affine3A::IDENTITY,
                size: 1.0,
                squash,
            };
        };
        let height = hung.size.y / main_part.size.y;
        let width = hung.size.x / main_part.size.x;
        // The middle of the part, from the middle of the whole picture of the main layer.
        let middle = part.corner + part.size / 2.0 - main_part.corner - main_part.size / 2.0;
        let middle = Vec3::new(middle.x * width, -middle.y * height, -hung.distance);
        let frame = LayerFrame::of(own, part);
        let size = part.size.y * height / frame.size.y;
        let pose = camera_pose(main, main_part)
            * Affine3A::from_scale_rotation_translation(Vec3::splat(size), Quat::IDENTITY, middle)
            * Affine3A::from_translation(Vec3::Z * frame.distance)
            * camera_pose(own, part).inverse();
        Self { pose, size, squash }
    }

    /// Where a place of the layer is in the world.
    pub fn place(&self, place: Vec3) -> Vec3 {
        self.pose.transform_point3(place * self.squash)
    }

    /// How something goes in the layer when it goes some way in the world.
    pub fn way_back(&self, way: Vec3) -> Vec3 {
        self.pose.inverse().transform_vector3(way) / self.squash
    }

    /// The turn of the axes of the layer in the world.
    pub fn rotation(&self) -> Quat {
        let (_, rotation, _) = self.pose.to_scale_rotation_translation();
        rotation
    }

    /// What makes the units of the layer square.
    pub const fn squash(&self) -> Vec3 {
        self.squash
    }

    /// From the layer, in square units, to the world.
    pub(super) const fn pose(&self) -> Affine3A {
        self.pose
    }

    /// The camera that sees in the layer what a camera sees in the world.
    pub fn camera(&self, camera: &CameraView) -> CameraView {
        let back = self.pose.inverse();
        let [eye, focus] = [camera.eye, camera.focus].map(|place| back.transform_point3(place));
        let up = camera.view().inverse().transform_vector3(Vec3::Y);
        let up = back.transform_vector3(up).normalize_or(Vec3::Y);
        let ahead = (focus - eye).normalize_or(Vec3::NEG_Z);
        let across = ahead.cross(Vec3::Y);
        // A camera that looks straight up or down has no upright of its own.
        let (focus, across) = if across.length() < LEAST_ACROSS {
            let aside = focus + up * eye.distance(focus) * LEAST_ACROSS * 2.0;
            (aside, (aside - eye).cross(Vec3::Y))
        } else {
            (focus, across)
        };
        let right = across.normalize_or(Vec3::X);
        let upright = right.cross((focus - eye).normalize_or(Vec3::NEG_Z));
        CameraView {
            eye,
            focus,
            roll: right.dot(up).atan2(upright.dot(up)),
            lens: Lens {
                shape: match camera.lens.shape {
                    LensShape::Flat { size } => LensShape::Flat {
                        size: size / self.size,
                    },
                    shape @ LensShape::Perspective { .. } => shape,
                },
                near: camera.lens.near / self.size,
                far: camera.lens.far / self.size,
            },
        }
    }
}

/// Where the camera of a layer is, X to its right, Y up and Z backwards, a flat one being in front of the middle of
/// its part.
pub(super) fn camera_pose(camera: Option<&CameraMoment>, part: ScreenPart) -> Affine3A {
    camera.map_or_else(
        || {
            let middle = LayerFrame::FLAT.size * part.size / 2.0 * Vec2::new(1.0, -1.0);
            Affine3A::from_translation(middle.extend(0.0))
        },
        |camera| Affine3A::from_mat4(seen_from(camera).view()).inverse(),
    )
}

#[cfg(test)]
mod tests {
    use capsule_model::scene::Framing;
    use glam::Mat4;

    use super::*;
    use crate::screen::moment::flat_view;

    fn camera(eye: Vec3, focus: Vec3, field_of_view: f32) -> CameraMoment {
        CameraMoment {
            eye,
            focus,
            roll: 0.3,
            field_of_view,
            near: 10.0,
            far: 40_000.0,
        }
    }

    fn hung(camera: &CameraMoment) -> Option<LayerFrame> {
        Some(LayerFrame::of(Some(camera), ScreenPart::WHOLE))
    }

    fn seen(view: &CameraView, place: Vec3) -> Vec2 {
        let matrix: Mat4 = view.lens.projection(Framing::default()) * view.view();
        matrix.project_point3(place).truncate()
    }

    #[test]
    fn a_layer_with_the_same_optics_is_seen_as_on_the_picture() {
        let main = camera(Vec3::new(100.0, 200.0, 300.0), Vec3::new(0.0, 50.0, 0.0), 40.0);
        let own = camera(Vec3::ZERO, Vec3::NEG_Z, 40.0);
        let space = LayerSpace::new([Some(&main), Some(&own)], [ScreenPart::WHOLE; 2], hung(&main));
        for place in [Vec3::new(10.0, -40.0, -600.0), Vec3::new(-200.0, 90.0, -900.0)] {
            let expected = seen(&seen_from(&own), place);
            let actual = seen(&seen_from(&main), space.place(place));
            assert!(actual.abs_diff_eq(expected, 1e-3), "{actual} is not {expected}");
        }
    }

    #[test]
    fn a_flat_layer_hangs_where_the_picture_of_the_main_one_is() {
        let main = camera(Vec3::new(0.0, 100.0, 900.0), Vec3::ZERO, 30.0);
        let places = [
            Vec3::ZERO,
            Vec3::new(640.0, -448.0, 0.0),
            Vec3::new(100.0, -50.0, 0.0),
        ];
        for distance in [80.0, 900.0] {
            let frame = LayerFrame::of(Some(&main), ScreenPart::WHOLE).at(distance);
            let space = LayerSpace::new([Some(&main), None], [ScreenPart::WHOLE; 2], Some(frame));
            for place in places {
                let expected = seen(&flat_view(ScreenPart::WHOLE), place);
                let hung = space.place(place);
                let actual = seen(&seen_from(&main), hung);
                assert!(actual.abs_diff_eq(expected, 1e-3), "{actual} is not {expected}");
                let ahead = (main.focus - main.eye).normalize();
                assert!(((hung - main.eye).dot(ahead) - distance).abs() < 0.1);
            }
        }
    }

    #[test]
    fn a_layer_is_seen_in_its_own_space_as_in_the_world() {
        let main = camera(Vec3::new(100.0, 200.0, 300.0), Vec3::new(0.0, 50.0, 0.0), 40.0);
        let own = camera(Vec3::new(5.0, 0.0, 80.0), Vec3::new(0.0, 0.0, 10.0), 55.0);
        let part = ScreenPart {
            corner: Vec2::new(0.5, 0.25),
            size: Vec2::splat(0.5),
        };
        let space = LayerSpace::new([Some(&main), Some(&own)], [ScreenPart::WHOLE, part], hung(&main));
        let world = seen_from(&camera(Vec3::new(500.0, 80.0, -700.0), Vec3::ZERO, 35.0));
        let inside = space.camera(&world);
        for place in [Vec3::new(3.0, -4.0, 10.0), Vec3::new(-20.0, 9.0, 1.0)] {
            let expected = seen(&world, space.place(place));
            assert!(seen(&inside, place).abs_diff_eq(expected, 1e-3));
        }
        // The middle of what the camera shows is in the middle of the part.
        let middle = seen(&seen_from(&main), space.place(own.focus));
        assert!(middle.abs_diff_eq(Vec2::new(0.5, 0.0), 1e-3), "{middle}");
    }

    #[test]
    fn a_camera_that_looks_straight_down_still_sees() {
        let space = LayerSpace::new([None, None], [ScreenPart::WHOLE; 2], None);
        let world = CameraView {
            eye: Vec3::Y * 500.0,
            focus: Vec3::X * 0.01,
            roll: 0.0,
            ..flat_view(ScreenPart::WHOLE)
        };
        let inside = space.camera(&world);
        assert!(inside.view().is_finite());
    }
}
